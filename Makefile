.PHONY: build build-release run check clean install-desktop

build:
	./scripts/build-all.sh debug

build-release:
	./scripts/build-all.sh release

run:
	cargo run

check:
	cargo check

install-desktop:
	./scripts/install-desktop.sh

clean:
	cargo clean
