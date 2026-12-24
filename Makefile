.PHONY: clean run test x-auth

clean:
	rm -rf target
	cargo clean

run:
	cargo run

# X の最初のトークンを取得して canister に保存する
x-auth:
	cargo run -- x-auth

# bot と canister のテスト
test:
	cargo test
	cd canisters/data && cargo test
