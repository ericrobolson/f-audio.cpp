.PHONY: build build-release run test test-once install clean

build:
	cargo build

build-release:
	cargo build --release

run:
	cargo run -- $(ARGS)

test:
	cargo watch -x "test --all-features"

test-once:
	cargo test --all-features

install: build-release
	mkdir -p ~/bin
	install -m 755 target/release/f-audio ~/bin/f-audio

clean:
	cargo clean
