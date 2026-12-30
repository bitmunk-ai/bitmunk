.PHONY: all core bootstrap bootstrap-fast verify-compat emit-bootstrap-c selfhost runtime runtime-musl acorn verifier tools test test-core test-selfhost test-acorn test-verifier test-tools test-examples test-runtime clean

ROOT := $(CURDIR)
BOOTSTRAP_DIR := $(ROOT)/target/bootstrap
COMPILER_DIR := $(ROOT)/core/compiler
ACORN_DIR := $(ROOT)/core/acorn
VERIFIER_DIR := $(ROOT)/core/verifier
RUNTIME_DIR := $(ROOT)/core/runtime
ifeq ($(origin CC),default)
CC := clang
endif

all: bootstrap

core: bootstrap

bootstrap:
	@./scripts/bootstrap.sh

bootstrap-fast:
	@./scripts/bootstrap.sh --prebuilt-runtime

verify-compat:
	@BITMUNK_VERIFY_MIN_COMPAT=1 ./scripts/bootstrap.sh --prebuilt-runtime

emit-bootstrap-c:
	@mkdir -p $(BOOTSTRAP_DIR)
	BITMUNK_HOME="$(ROOT)" $(ROOT)/bin/bitmunk build "$(COMPILER_DIR)" --release --no-liveness --skip-tests -o $(BOOTSTRAP_DIR)/bitmunk-bootstrap-check --emit-c $(BOOTSTRAP_DIR)/bitmunk-bootstrap.c
	@echo "Emitted portable C11 bootstrap compiler source: $(BOOTSTRAP_DIR)/bitmunk-bootstrap.c"

selfhost:
	@mkdir -p $(BOOTSTRAP_DIR) $(ROOT)/bin
	BITMUNK_HOME="$(ROOT)" $(ROOT)/bin/bitmunk test "$(COMPILER_DIR)"
	BITMUNK_HOME="$(ROOT)" $(ROOT)/bin/bitmunk build "$(COMPILER_DIR)" -o $(BOOTSTRAP_DIR)/bitmunk-next --emit-c $(BOOTSTRAP_DIR)/next.c
	BITMUNK_HOME="$(ROOT)" $(BOOTSTRAP_DIR)/bitmunk-next build "$(COMPILER_DIR)" -o $(BOOTSTRAP_DIR)/bitmunk-verify --emit-c $(BOOTSTRAP_DIR)/verify.c
	diff -u $(BOOTSTRAP_DIR)/next.c $(BOOTSTRAP_DIR)/verify.c
	cp $(BOOTSTRAP_DIR)/bitmunk-next $(ROOT)/bin/bitmunk
	rm -f $(ROOT)/bin/acorn
	BITMUNK_HOME="$(ROOT)" $(ROOT)/bin/bitmunk build "$(ACORN_DIR)" --release -o $(ROOT)/bin/acorn --emit-c $(BOOTSTRAP_DIR)/acorn.c
	BITMUNK_HOME="$(ROOT)" $(ROOT)/bin/bitmunk build "$(VERIFIER_DIR)" --release -o $(BOOTSTRAP_DIR)/bitmunk-core-next --emit-c $(BOOTSTRAP_DIR)/bitmunk-core.c
	mv $(BOOTSTRAP_DIR)/bitmunk-core-next $(ROOT)/bin/bitmunk-core
	@echo "Self-hosted rebuild complete: bin/bitmunk + standalone bin/acorn + bin/bitmunk-core (fixed-point verified)"

runtime:
	@mkdir -p $(ROOT)/lib
	cargo build --release --manifest-path $(RUNTIME_DIR)/Cargo.toml
	@for f in libbitmunk_core.a libbitmunk_rt.a libbitmunk_ai.a; do \
		if ! cmp -s "$(RUNTIME_DIR)/target/release/$$f" "$(ROOT)/lib/$$f"; then \
			cp "$(RUNTIME_DIR)/target/release/$$f" "$(ROOT)/lib/$$f"; \
		fi; \
	done

runtime-musl:
	@mkdir -p $(ROOT)/lib/musl
	cargo build --release --target x86_64-unknown-linux-musl --manifest-path $(RUNTIME_DIR)/Cargo.toml
	@for f in libbitmunk_core.a libbitmunk_rt.a libbitmunk_ai.a; do \
		if ! cmp -s "$(RUNTIME_DIR)/target/x86_64-unknown-linux-musl/release/$$f" "$(ROOT)/lib/musl/$$f"; then \
			cp "$(RUNTIME_DIR)/target/x86_64-unknown-linux-musl/release/$$f" "$(ROOT)/lib/musl/$$f"; \
		fi; \
	done
	@uw="$$(rustc --print sysroot)/lib/rustlib/x86_64-unknown-linux-musl/lib/self-contained/libunwind.a"; \
	if [ -f "$$uw" ] && ! cmp -s "$$uw" "$(ROOT)/lib/musl/libunwind.a"; then \
		cp "$$uw" "$(ROOT)/lib/musl/libunwind.a"; \
	fi

$(ROOT)/lib/libbitmunk_core.a:
	@$(MAKE) runtime

acorn:
	@mkdir -p $(ROOT)/bin $(BOOTSTRAP_DIR)
	rm -f $(ROOT)/bin/acorn
	BITMUNK_HOME="$(ROOT)" $(ROOT)/bin/bitmunk build "$(ACORN_DIR)" --release -o $(ROOT)/bin/acorn --emit-c $(BOOTSTRAP_DIR)/acorn.c

verifier:
	@mkdir -p $(ROOT)/bin $(BOOTSTRAP_DIR)
	BITMUNK_HOME="$(ROOT)" $(ROOT)/bin/bitmunk build "$(VERIFIER_DIR)" --release -o $(ROOT)/bin/bitmunk-core --emit-c $(BOOTSTRAP_DIR)/bitmunk-core.c

tools:
	@mkdir -p $(ROOT)/bin
	BITMUNK_HOME="$(ROOT)" $(ROOT)/bin/bitmunk build tools/bmdock --release -o $(ROOT)/bin/bmdock

test: test-core test-tools test-examples

test-core: test-runtime test-selfhost test-acorn test-verifier

test-selfhost:
	BITMUNK_HOME="$(ROOT)" $(ROOT)/bin/bitmunk check "$(COMPILER_DIR)" --json
	BITMUNK_HOME="$(ROOT)" $(ROOT)/bin/bitmunk test "$(COMPILER_DIR)"

test-acorn:
	BITMUNK_HOME="$(ROOT)" $(ROOT)/bin/bitmunk check "$(ACORN_DIR)" --json
	BITMUNK_HOME="$(ROOT)" $(ROOT)/bin/bitmunk test "$(ACORN_DIR)"

test-verifier:
	BITMUNK_HOME="$(ROOT)" $(ROOT)/bin/bitmunk check "$(VERIFIER_DIR)" --json
	BITMUNK_HOME="$(ROOT)" $(ROOT)/bin/bitmunk test "$(VERIFIER_DIR)" --json
	$(ROOT)/bin/bitmunk-core version

test-tools:
	BITMUNK_HOME="$(ROOT)" $(ROOT)/bin/bitmunk test tools/bmdock --json

test-examples:
	BITMUNK_HOME="$(ROOT)" $(ROOT)/bin/acorn test examples/ai_triage_engine --json
	BITMUNK_HOME="$(ROOT)" $(ROOT)/bin/bitmunk test examples/verified_triage_core --json

test-runtime:
	cargo test --manifest-path $(RUNTIME_DIR)/Cargo.toml -- --test-threads=1

clean:
	rm -rf $(ROOT)/bin $(ROOT)/lib $(ROOT)/target $(COMPILER_DIR)/target $(ACORN_DIR)/target $(VERIFIER_DIR)/target $(RUNTIME_DIR)/target $(ROOT)/tools/bmdock/target
