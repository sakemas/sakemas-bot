use candid::{CandidType, Deserialize, Principal};
use ic_stable_structures::memory_manager::{MemoryId, MemoryManager, VirtualMemory};
use ic_stable_structures::storable::Bound;
use ic_stable_structures::{DefaultMemoryImpl, StableBTreeMap, Storable};
use std::borrow::Cow;
use std::cell::RefCell;

type Mem = VirtualMemory<DefaultMemoryImpl>;
type Map<K, V> = StableBTreeMap<K, V, Mem>;

const M_IDOLS: MemoryId = MemoryId::new(0);
const M_ANNOUNCEMENTS: MemoryId = MemoryId::new(1);
const M_META: MemoryId = MemoryId::new(2);
const M_TWITTER: MemoryId = MemoryId::new(3);

pub const MAX_CONTENT_CHARS: usize = 2000;

#[derive(CandidType, Deserialize, Clone, Debug, PartialEq)]
pub struct Idol {
    pub name: String,
}

#[derive(CandidType, Deserialize, Clone, Debug, PartialEq)]
pub struct Announcement {
    pub content: String,
    pub specified_date: Option<String>,
    pub created_at: u64,
    pub usage_count: u32,
    pub idol_ids: Vec<u64>,
}

#[derive(CandidType, Deserialize, Clone, Debug, PartialEq)]
pub struct TwitterToken {
    /// 配置済みの版が `opt text` で保存しているので合わせる。`text` にすると既存の値を読めない
    pub token_type: Option<String>,
    pub expires_in: Option<i64>,
    pub access_token: String,
    pub scope: Option<String>,
    pub refresh_token: String,
}

#[derive(CandidType, Deserialize, Clone, Debug)]
pub struct Meta {
    pub next_idol_id: u64,
    pub next_announcement_id: u64,
    pub admin: Option<Principal>,
}

impl Default for Meta {
    fn default() -> Self {
        Self {
            next_idol_id: 1,
            next_announcement_id: 1,
            admin: None,
        }
    }
}

/// Storable は candid で包む
///
/// 手書きより遅いが、データが小さく、フィールド追加にも耐える
macro_rules! storable_via_candid {
    ($t:ty) => {
        impl Storable for $t {
            fn to_bytes(&self) -> Cow<'_, [u8]> {
                Cow::Owned(candid::encode_one(self).expect("encode"))
            }
            fn into_bytes(self) -> Vec<u8> {
                candid::encode_one(self).expect("encode")
            }
            fn from_bytes(bytes: Cow<[u8]>) -> Self {
                candid::decode_one(&bytes).expect("decode")
            }
            const BOUND: Bound = Bound::Unbounded;
        }
    };
}

storable_via_candid!(Idol);
storable_via_candid!(Announcement);
storable_via_candid!(Meta);
storable_via_candid!(TwitterToken);

thread_local! {
    static MEMORY_MANAGER: RefCell<MemoryManager<DefaultMemoryImpl>> =
        RefCell::new(MemoryManager::init(DefaultMemoryImpl::default()));

    static IDOLS: RefCell<Map<u64, Idol>> = MEMORY_MANAGER.with(|m| {
        RefCell::new(StableBTreeMap::init(m.borrow().get(M_IDOLS)))
    });

    static ANNOUNCEMENTS: RefCell<Map<u64, Announcement>> = MEMORY_MANAGER.with(|m| {
        RefCell::new(StableBTreeMap::init(m.borrow().get(M_ANNOUNCEMENTS)))
    });

    static META: RefCell<Map<u8, Meta>> = MEMORY_MANAGER.with(|m| {
        RefCell::new(StableBTreeMap::init(m.borrow().get(M_META)))
    });

    static TWITTER: RefCell<Map<u64, TwitterToken>> = MEMORY_MANAGER.with(|m| {
        RefCell::new(StableBTreeMap::init(m.borrow().get(M_TWITTER)))
    });
}

fn meta() -> Meta {
    META.with(|m| m.borrow().get(&0).unwrap_or_default())
}

fn set_meta(value: Meta) {
    META.with(|m| m.borrow_mut().insert(0, value));
}

fn assert_admin() -> Result<(), String> {
    let caller = ic_cdk::api::msg_caller();
    match meta().admin {
        Some(admin) if admin == caller => Ok(()),
        Some(_) => Err("not authorized".to_string()),
        None => Err("admin is not set".to_string()),
    }
}

/// "YYYY-MM-DD" の形だけ検査する
///
/// 暦の妥当性は Discord 側で担保する
fn valid_date(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b[..4].iter().all(u8::is_ascii_digit)
        && b[5..7].iter().all(u8::is_ascii_digit)
        && b[8..].iter().all(u8::is_ascii_digit)
}

fn create_idol_impl(name: &str) -> Result<u64, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("idol name must not be empty".to_string());
    }
    let mut m = meta();
    let id = m.next_idol_id;
    m.next_idol_id += 1;
    set_meta(m);
    IDOLS.with(|map| map.borrow_mut().insert(id, Idol { name: name.to_string() }));
    Ok(id)
}

fn create_announcement_impl(
    content: &str,
    specified_date: Option<String>,
    mut idol_ids: Vec<u64>,
    now: u64,
) -> Result<u64, String> {
    let content = content.trim();
    if content.is_empty() {
        return Err("content must not be empty".to_string());
    }
    if content.chars().count() > MAX_CONTENT_CHARS {
        return Err(format!("content exceeds {MAX_CONTENT_CHARS} characters"));
    }
    if let Some(d) = specified_date.as_deref() {
        if !valid_date(d) {
            return Err("specified_date must be YYYY-MM-DD".to_string());
        }
    }

    idol_ids.sort_unstable();
    idol_ids.dedup();

    for id in &idol_ids {
        let exists = IDOLS.with(|map| map.borrow().contains_key(id));
        if !exists {
            return Err(format!("idol {id} does not exist"));
        }
    }

    let mut m = meta();
    let id = m.next_announcement_id;
    m.next_announcement_id += 1;
    set_meta(m);

    ANNOUNCEMENTS.with(|map| {
        map.borrow_mut().insert(
            id,
            Announcement {
                content: content.to_string(),
                specified_date,
                created_at: now,
                usage_count: 0,
                idol_ids,
            },
        )
    });
    Ok(id)
}

fn bump_usage_impl(id: u64) -> Result<u32, String> {
    ANNOUNCEMENTS.with(|map| {
        let mut map = map.borrow_mut();
        let mut ann = map.get(&id).ok_or_else(|| format!("announcement {id} not found"))?;
        ann.usage_count = ann.usage_count.saturating_add(1);
        let count = ann.usage_count;
        map.insert(id, ann);
        Ok(count)
    })
}

/// 使用回数が最も少ない告知を1件返し、使用回数を増やす
fn next_announcement_impl() -> Option<(u64, String)> {
    let target = ANNOUNCEMENTS.with(|map| {
        map.borrow()
            .iter()
            .map(|e| (*e.key(), e.value().usage_count))
            .min_by_key(|(_, count)| *count)
    })?;
    let id = target.0;

    ANNOUNCEMENTS.with(|map| {
        let mut map = map.borrow_mut();
        let mut ann = map.get(&id)?;
        let content = ann.content.clone();
        ann.usage_count = ann.usage_count.saturating_add(1);
        map.insert(id, ann);
        Some((id, content))
    })
}

fn delete_announcement_impl(id: u64) -> Result<(), String> {
    let removed = ANNOUNCEMENTS.with(|map| map.borrow_mut().remove(&id));
    match removed {
        Some(_) => Ok(()),
        None => Err(format!("announcement {id} not found")),
    }
}

fn clear_announcements_impl() -> u64 {
    let ids: Vec<u64> = ANNOUNCEMENTS.with(|map| map.borrow().iter().map(|e| *e.key()).collect());
    let n = ids.len() as u64;
    ANNOUNCEMENTS.with(|map| {
        for id in ids {
            map.borrow_mut().remove(&id);
        }
    });
    n
}

#[ic_cdk::init]
fn init() {
    // インストールを実行した principal（= コントローラ）を初期の admin にする
    let mut m = meta();
    m.admin = Some(ic_cdk::api::msg_caller());
    set_meta(m);
}

#[ic_cdk::update]
fn set_admin(admin: Principal) -> Result<(), String> {
    assert_admin()?;
    let mut m = meta();
    m.admin = Some(admin);
    set_meta(m);
    Ok(())
}

#[ic_cdk::query]
fn get_admin() -> Option<Principal> {
    meta().admin
}

#[ic_cdk::update]
fn create_idol(name: String) -> Result<u64, String> {
    assert_admin()?;
    create_idol_impl(&name)
}

#[ic_cdk::query]
fn list_idols() -> Vec<(u64, Idol)> {
    IDOLS.with(|map| map.borrow().iter().map(|e| e.into_pair()).collect())
}

#[ic_cdk::update]
fn create_announcement(
    content: String,
    specified_date: Option<String>,
    idol_ids: Vec<u64>,
) -> Result<u64, String> {
    assert_admin()?;
    create_announcement_impl(&content, specified_date, idol_ids, ic_cdk::api::time())
}

#[ic_cdk::query]
fn get_announcement(id: u64) -> Option<Announcement> {
    ANNOUNCEMENTS.with(|map| map.borrow().get(&id))
}

#[ic_cdk::query]
fn list_announcements(from: Option<u64>, limit: u32) -> Vec<(u64, Announcement)> {
    let start = from.unwrap_or(0);
    ANNOUNCEMENTS.with(|map| {
        map.borrow()
            .range(start..)
            .take(limit as usize)
            .map(|e| e.into_pair())
            .collect()
    })
}

#[ic_cdk::update]
fn next_announcement() -> Result<Option<(u64, String)>, String> {
    assert_admin()?;
    Ok(next_announcement_impl())
}

#[ic_cdk::update]
fn bump_usage(id: u64) -> Result<u32, String> {
    assert_admin()?;
    bump_usage_impl(id)
}

#[ic_cdk::update]
fn delete_announcement(id: u64) -> Result<(), String> {
    assert_admin()?;
    delete_announcement_impl(id)
}

#[ic_cdk::update]
fn clear_announcements() -> Result<u64, String> {
    assert_admin()?;
    Ok(clear_announcements_impl())
}

/// キー1の単一レコードとして持つ
///
/// 読み出しを update にするのは、秘密を単一レプリカに返さないため
#[ic_cdk::update]
fn put_twitter_token(token: TwitterToken) -> Result<(), String> {
    assert_admin()?;
    TWITTER.with(|map| map.borrow_mut().insert(1, token));
    Ok(())
}

#[ic_cdk::update]
fn get_twitter_token() -> Result<Option<TwitterToken>, String> {
    assert_admin()?;
    Ok(TWITTER.with(|map| map.borrow().get(&1)))
}

ic_cdk::export_candid!();

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn date_shape_validation() {
        assert!(valid_date("2026-10-24"));
        assert!(!valid_date("2026-1-24"));
        assert!(!valid_date("20261024"));
        assert!(!valid_date("2026-10-2x"));
        assert!(!valid_date(""));
    }

    #[test]
    fn content_length_is_bounded() {
        let long: String = "あ".repeat(MAX_CONTENT_CHARS + 1);
        assert!(create_announcement_impl(&long, None, vec![], 0).is_err());

        let max: String = "あ".repeat(MAX_CONTENT_CHARS);
        let preview = max.chars().count();
        assert_eq!(preview, MAX_CONTENT_CHARS);
        // 上限ちょうどは通る
        assert!(create_announcement_impl(&max, None, vec![], 0).is_ok());
    }

    #[test]
    fn announcement_rejects_unknown_idol() {
        let err = create_announcement_impl("test", None, vec![9999], 0).unwrap_err();
        assert!(err.contains("does not exist"), "unexpected: {err}");
    }

    #[test]
    fn announce_then_bump_and_delete() {
        let idol = create_idol_impl("テスト").unwrap();
        let id = create_announcement_impl(
            "  本文  ",
            Some("2026-10-24".to_string()),
            vec![idol, idol],
            1_000,
        )
        .unwrap();

        let ann = ANNOUNCEMENTS.with(|m| m.borrow().get(&id)).unwrap();
        assert_eq!(ann.content, "本文", "前後の空白は落とす");
        assert_eq!(ann.idol_ids, vec![idol], "重複は畳む");
        assert_eq!(ann.created_at, 1_000);

        assert_eq!(bump_usage_impl(id).unwrap(), 1);
        assert_eq!(bump_usage_impl(id).unwrap(), 2);

        delete_announcement_impl(id).unwrap();
        assert!(get_announcement(id).is_none());
        assert!(delete_announcement_impl(id).is_err());
    }

    #[test]
    fn ids_start_at_one_and_never_reuse() {
        let a = create_idol_impl("A").unwrap();
        let _ = create_idol_impl("B").unwrap();
        assert!(a >= 1, "SERIAL と同じく 1 始まり");

        let ann1 = create_announcement_impl("x", None, vec![], 0).unwrap();
        delete_announcement_impl(ann1).unwrap();
        let ann2 = create_announcement_impl("y", None, vec![], 0).unwrap();
        assert!(ann2 > ann1, "削除しても ID を再利用しない");
    }

    #[test]
    fn next_announcement_picks_least_used_and_bumps() {
        let a = create_announcement_impl("A", None, vec![], 0).unwrap();
        let b = create_announcement_impl("B", None, vec![], 0).unwrap();

        // 使用回数が同じなら ID 昇順で先のものが選ばれる
        assert_eq!(next_announcement_impl().unwrap().0, a);
        // A が 1 になったので、次は B
        assert_eq!(next_announcement_impl().unwrap().0, b);

        let ann = ANNOUNCEMENTS.with(|m| m.borrow().get(&a)).unwrap();
        assert_eq!(ann.usage_count, 1);
    }

    #[test]
    fn clear_removes_all_announcements() {
        create_announcement_impl("A", None, vec![], 0).unwrap();
        create_announcement_impl("B", None, vec![], 0).unwrap();

        assert_eq!(clear_announcements_impl(), 2);
        assert!(list_announcements(None, u32::MAX).is_empty());
        assert_eq!(clear_announcements_impl(), 0);
    }

    #[test]
    fn twitter_token_storable_roundtrip() {
        let t = TwitterToken {
            token_type: Some("bearer".to_string()),
            expires_in: Some(7200),
            access_token: "a".to_string(),
            scope: Some("tweet.read".to_string()),
            refresh_token: "r".to_string(),
        };
        let back = TwitterToken::from_bytes(Cow::Owned(t.to_bytes().to_vec()));
        assert_eq!(t, back);
    }

    /// 配置済みの版が保存した形
    #[derive(CandidType)]
    struct DeployedTwitterToken {
        scope: Option<String>,
        access_token: String,
        refresh_token: String,
        expires_in: Option<i64>,
        token_type: Option<String>,
    }

    #[test]
    fn token_stored_by_deployed_version_is_readable() {
        for token_type in [Some("bearer".to_string()), None] {
            let bytes = candid::encode_one(DeployedTwitterToken {
                scope: None,
                access_token: "a".to_string(),
                refresh_token: "r".to_string(),
                expires_in: Some(7200),
                token_type: token_type.clone(),
            })
            .unwrap();
            let token = TwitterToken::from_bytes(Cow::Owned(bytes));
            assert_eq!(token.token_type, token_type);
            assert_eq!(token.refresh_token, "r");
        }
    }

    #[test]
    fn storable_roundtrip() {
        let ann = Announcement {
            content: "テスト".to_string(),
            specified_date: Some("2026-10-24".to_string()),
            created_at: 123,
            usage_count: 7,
            idol_ids: vec![1, 2, 3],
        };
        let bytes = ann.to_bytes().to_vec();
        let back = Announcement::from_bytes(Cow::Owned(bytes));
        assert_eq!(ann, back);
    }
}
