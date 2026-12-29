.PHONY: all core bootstrap bootstrap-fast verify-compat bootstrap-stage0 selfhost runtime runtime-musl stage0 promote-stage0 acorn verifier tools test test-core test-selfhost test-acorn test-verifier test-tools test-examples test-runtime test-stage0 clean

ROOT := $(CURDIR)
BOOTSTRAP_DIR := $(ROOT)/target/bootstrap
COMPILER_DIR := $(ROOT)/core/compiler
ACORN_DIR := $(ROOT)/core/acorn
VERIFIER_DIR := $(ROOT)/core/verifier
RUNTIME_DIR := $(ROOT)/core/runtime
STAGE0_DIR := $(ROOT)/core/stage0
STAGE0_BIN := $(ROOT)/bin/bitmunk-stage0
STAGE0_DEPS := $(STAGE0_DIR)/bitmunk_stage0.c $(wildcard $(ROOT)/core/include/*.h) $(ROOT)/lib/libbitmunk_core.a
ifeq ($(origin CC),default)
CC := clang
endif
STAGE0_CFLAGS := -std=c11 -O2 -Wno-unused-function -Wno-unused-parameter -Wno-unused-variable -Wno-unused-label -Wno-unused-but-set-variable -Wno-parentheses-equality -Wno-return-type

all: bootstrap

core: bootstrap

bootstrap:
	@./scripts/bootstrap.sh

bootstrap-fast:
	@./scripts/bootstrap.sh --prebuilt-runtime

verify-compat:
	@BITMUNK_VERIFY_MIN_COMPAT=1 ./scripts/bootstrap.sh --prebuilt-runtime

bootstrap-stage0:
	@./scripts/bootstrap.sh --from-stage0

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

$(ROOT)/lib/libbitmunk_core.a:
	@$(MAKE) runtime

$(STAGE0_BIN): $(STAGE0_DEPS)
	@mkdir -p $(ROOT)/bin
	$(CC) $(STAGE0_CFLAGS) -I $(ROOT)/core/include $(STAGE0_DIR)/bitmunk_stage0.c $(ROOT)/lib/libbitmunk_core.a -lpthread -ldl -lm -o $(STAGE0_BIN)

stage0: $(STAGE0_BIN)

promote-stage0:
	@test -f $(ROOT)/lib/libbitmunk_core.a || $(MAKE) runtime
	@mkdir -p $(BOOTSTRAP_DIR) $(ROOT)/bin
	BITMUNK_HOME="$(ROOT)" $(ROOT)/bin/bitmunk test "$(COMPILER_DIR)"
	BITMUNK_HOME="$(ROOT)" $(ROOT)/bin/bitmunk build "$(COMPILER_DIR)" --skip-tests -o $(BOOTSTRAP_DIR)/bitmunk-p1 --emit-c $(BOOTSTRAP_DIR)/p1.c
	BITMUNK_HOME="$(ROOT)" $(BOOTSTRAP_DIR)/bitmunk-p1 build "$(COMPILER_DIR)" --skip-tests -o $(BOOTSTRAP_DIR)/bitmunk-p2 --emit-c $(BOOTSTRAP_DIR)/p2.c
	diff -u $(BOOTSTRAP_DIR)/p1.c $(BOOTSTRAP_DIR)/p2.c
	BITMUNK_HOME="$(ROOT)" $(BOOTSTRAP_DIR)/bitmunk-p2 build "$(COMPILER_DIR)" --release --no-liveness --skip-tests -o $(BOOTSTRAP_DIR)/bitmunk-stage0-next --emit-c $(STAGE0_DIR)/bitmunk_stage0.next.c
	$(CC) $(STAGE0_CFLAGS) -I $(ROOT)/core/include $(STAGE0_DIR)/bitmunk_stage0.next.c $(ROOT)/lib/libbitmunk_core.a -lpthread -ldl -lm -o $(BOOTSTRAP_DIR)/bitmunk-stage0-check
	$(BOOTSTRAP_DIR)/bitmunk-stage0-check --version >/dev/null
	mv $(STAGE0_DIR)/bitmunk_stage0.next.c $(STAGE0_DIR)/bitmunk_stage0.c
	cp $(BOOTSTRAP_DIR)/bitmunk-stage0-check $(ROOT)/bin/bitmunk-stage0
	@echo "Promoted verified fixed-point C11 snapshot to core/stage0/bitmunk_stage0.c"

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

test-stage0: stage0
	$(ROOT)/bin/bitmunk-stage0 --version
	BITMUNK_HOME="$(ROOT)" $(ROOT)/bin/bitmunk-stage0 check "$(VERIFIER_DIR)" --json

clean:
	rm -rf $(ROOT)/bin $(ROOT)/lib $(ROOT)/target $(COMPILER_DIR)/target $(ACORN_DIR)/target $(VERIFIER_DIR)/target $(RUNTIME_DIR)/target $(ROOT)/tools/bmdock/target
