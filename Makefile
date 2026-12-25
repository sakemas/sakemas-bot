.PHONY: clean run test x-auth

clean:
	rm -rf target
	cargo clean

run:
	set -a; . ./.env; set +a; cargo run

# X の最初のトークンを取得して canister に保存する
x-auth:
	set -a; . ./.env; set +a; cargo run -- x-auth

# bot と canister のテスト
test:
	cargo test
	cd canisters/data && cargo test
