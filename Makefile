.PHONY: all core bootstrap selfhost runtime runtime-musl stage0 promote-stage0 acorn verifier tools test test-core test-selfhost test-acorn test-verifier test-packages test-tools test-apps test-examples test-runtime test-stage0 clean

ROOT := $(CURDIR)
BOOTSTRAP_DIR := $(ROOT)/target/bootstrap
COMPILER_DIR := $(ROOT)/core/compiler
ACORN_DIR := $(ROOT)/core/acorn
VERIFIER_DIR := $(ROOT)/core/verifier
RUNTIME_DIR := $(ROOT)/core/runtime
STAGE0_DIR := $(ROOT)/core/stage0
ifeq ($(origin CC),default)
CC := clang
endif
STAGE0_CFLAGS := -std=c11 -O2 -Wno-unused-function -Wno-unused-parameter -Wno-unused-variable -Wno-unused-label -Wno-unused-but-set-variable -Wno-parentheses-equality -Wno-return-type

all: bootstrap

core: bootstrap

bootstrap:
	@./scripts/bootstrap.sh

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
	cp $(RUNTIME_DIR)/target/release/libbitmunk_core.a $(ROOT)/lib/libbitmunk_core.a
	cp $(RUNTIME_DIR)/target/release/libbitmunk_rt.a $(ROOT)/lib/libbitmunk_rt.a
	cp $(RUNTIME_DIR)/target/release/libbitmunk_ai.a $(ROOT)/lib/libbitmunk_ai.a

runtime-musl:
	@mkdir -p $(ROOT)/lib/musl
	cargo build --release --target x86_64-unknown-linux-musl --manifest-path $(RUNTIME_DIR)/Cargo.toml
	cp $(RUNTIME_DIR)/target/x86_64-unknown-linux-musl/release/libbitmunk_core.a $(ROOT)/lib/musl/libbitmunk_core.a
	cp $(RUNTIME_DIR)/target/x86_64-unknown-linux-musl/release/libbitmunk_rt.a $(ROOT)/lib/musl/libbitmunk_rt.a
	cp $(RUNTIME_DIR)/target/x86_64-unknown-linux-musl/release/libbitmunk_ai.a $(ROOT)/lib/musl/libbitmunk_ai.a

stage0:
	@test -f $(ROOT)/lib/libbitmunk_core.a || $(MAKE) runtime
	@mkdir -p $(ROOT)/bin
	$(CC) $(STAGE0_CFLAGS) -I $(ROOT)/core/include $(STAGE0_DIR)/bitmunk_stage0.c $(ROOT)/lib/libbitmunk_core.a -lpthread -ldl -lm -o $(ROOT)/bin/bitmunk-stage0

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

test: test-core test-packages test-tools test-apps test-examples

test-core: test-runtime test-stage0 test-selfhost test-acorn test-verifier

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

test-packages:
	BITMUNK_HOME="$(ROOT)" $(ROOT)/bin/acorn test packages/bm_json --json
	BITMUNK_HOME="$(ROOT)" $(ROOT)/bin/acorn test packages/bm_web_kit --json
	BITMUNK_HOME="$(ROOT)" $(ROOT)/bin/acorn test packages/bm_base64 --json
	BITMUNK_HOME="$(ROOT)" $(ROOT)/bin/acorn test packages/bm_nb3 --json
	BITMUNK_HOME="$(ROOT)" $(ROOT)/bin/acorn test packages/bm_odm --json

test-tools:
	BITMUNK_HOME="$(ROOT)" $(ROOT)/bin/bitmunk test tools/bmdock --json

test-apps:
	BITMUNK_HOME="$(ROOT)" $(ROOT)/bin/acorn verify apps/website --json
	BITMUNK_HOME="$(ROOT)" $(ROOT)/bin/acorn test apps/website --json
	BITMUNK_HOME="$(ROOT)" $(ROOT)/bin/acorn verify apps/registry --json
	BITMUNK_HOME="$(ROOT)" $(ROOT)/bin/acorn test apps/registry --json

test-examples:
	BITMUNK_HOME="$(ROOT)" $(ROOT)/bin/acorn verify examples/web_primitives_poc --json
	BITMUNK_HOME="$(ROOT)" $(ROOT)/bin/acorn test examples/web_primitives_poc --json
	BITMUNK_HOME="$(ROOT)" $(ROOT)/bin/acorn test examples/ai_triage_engine --json
	BITMUNK_HOME="$(ROOT)" $(ROOT)/bin/bitmunk test examples/verified_triage_core --json
	BITMUNK_HOME="$(ROOT)" $(ROOT)/bin/acorn verify examples/vibe_tracker --json
	BITMUNK_HOME="$(ROOT)" $(ROOT)/bin/acorn test examples/vibe_tracker --json
	BITMUNK_HOME="$(ROOT)" $(ROOT)/bin/acorn verify examples/vibe_crm --json
	BITMUNK_HOME="$(ROOT)" $(ROOT)/bin/acorn test examples/vibe_crm --json
	BITMUNK_HOME="$(ROOT)" $(ROOT)/bin/acorn verify examples/vibe_saas --json
	BITMUNK_HOME="$(ROOT)" $(ROOT)/bin/acorn test examples/vibe_saas --json
	BITMUNK_HOME="$(ROOT)" $(ROOT)/bin/acorn verify examples/vibe_game --json
	BITMUNK_HOME="$(ROOT)" $(ROOT)/bin/acorn test examples/vibe_game --json
	BITMUNK_HOME="$(ROOT)" $(ROOT)/bin/acorn verify examples/firestore_odm_service --json
	BITMUNK_HOME="$(ROOT)" $(ROOT)/bin/acorn test examples/firestore_odm_service --json

test-runtime:
	cargo test --manifest-path $(RUNTIME_DIR)/Cargo.toml -- --test-threads=1

test-stage0: stage0
	$(ROOT)/bin/bitmunk-stage0 --version
	BITMUNK_HOME="$(ROOT)" $(ROOT)/bin/bitmunk-stage0 check "$(VERIFIER_DIR)" --json

clean:
	rm -rf $(ROOT)/bin $(ROOT)/lib $(ROOT)/target $(COMPILER_DIR)/target $(ACORN_DIR)/target $(VERIFIER_DIR)/target $(RUNTIME_DIR)/target $(ROOT)/tools/bmdock/target $(ROOT)/apps/website/target $(ROOT)/apps/registry/target $(ROOT)/examples/vibe_tracker/target $(ROOT)/examples/vibe_crm/target $(ROOT)/examples/vibe_saas/target $(ROOT)/examples/vibe_game/target $(ROOT)/examples/firestore_odm_service/target
