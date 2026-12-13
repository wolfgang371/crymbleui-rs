# The static library a Rust program links (rust/crymbleui/build.rs finds it here), from ONE Crystal program,
# src/crymbleui_host/static_entry.cr, compiled by tools/compile.sh (its flags, the same on every system):
#
#   make -C host lib                    debug, into host/bin/debug/
#   make -C host lib PROFILE=release    --release, into host/bin/release/
#
# writes libcrymbleui.a (the program, compiled with -Dwithout_main), libcrymbleui.link (the link line the compiler
# prints for it, with the SFML directories it was built against) and libcrymbleui.vocab (the program's vocabulary:
# tools/dump.cr requires the same program). `make -C host golden` writes the port sweep's goldens beside them (one
# directory per port, golden/<port>/): library and goldens from one compiler and mode. libcrymbleui.stamp names one
# build of the library (its profile and a hash of it); each port's goldens carry a copy (`library`), and the sweep
# calls goldens stale whose copy is not the library's stamp (the library rebuilt after them, or another profile's).
# Runs `shards install` when lib/ is missing (a crymbleui checkout: shard.override.yml, see the repository's README).
# The library is refused when it calls iconv (`nm -u`): it is compiled without (tools/compile.sh), so that no engine
# links an LGPL library; an encoding call brought back into the host or crymbleui fails here, by name.
# `LIBFLAGS=--emit=llvm-ir` adds a flag to the library's compile only: there, it writes the library's IR beside it,
# bin/<profile>/crymbleui.ll, for crymbleui's x87 scan (.github/workflows/release.yml). A changed LIBFLAGS alone
# rebuilds nothing: remove bin/<profile>/ first.

PROFILE ?= debug
OUT := bin/$(PROFILE)
CRYMBLEUI := lib/crymble-ui
SFML := $(abspath $(CRYMBLEUI)/locallib/sfml3/lib/linux) $(abspath $(CRYMBLEUI)/locallib/csfml3/lib/linux)
space := $(eval) $(eval)
# the SFML libraries, for the compiler's link and for running what it built
RUN := LD_LIBRARY_PATH=$(subst $(space),:,$(SFML))
CRYSTAL_ENV := LIBRARY_PATH=$(subst $(space),:,$(SFML)) $(RUN)
CRYSTAL := $(CRYSTAL_ENV) crystal
LIBFLAGS ?=
ifeq ($(PROFILE),release)
  MODE := --release
else ifeq ($(PROFILE),debug)
  MODE :=
else
  $(error PROFILE is debug or release, not $(PROFILE))
endif
# every .cr under a directory, at any depth; every file under one
sources = $(foreach d,$(wildcard $(1)/*),$(call sources,$(d)) $(filter %.cr,$(d)))
files = $(foreach d,$(wildcard $(1)/*),$(if $(wildcard $(d)/.),$(call files,$(d)),$(d)))
# What the library's compile reads: the host's and crymbleui's sources, and what crymbleui's macros read at compile
# time - its shard.yml (`CrymbleUI::VERSION` is `shards version` of it: the dump's `version` line, tutorial 25's
# goldens) and its resources/ (`read_file`: the themes' JSON, the embedded font). Deliberately absent: the compiler
# and its standard library (a new compiler: remove bin/), the environment (no macro reads `env`), and the SFML
# libraries (linked, not compiled: the link line names their directories)
SOURCES := shard.yml $(call sources,src) $(call sources,$(CRYMBLEUI)/src) $(CRYMBLEUI)/shard.yml $(call files,$(CRYMBLEUI)/resources)
# THE SWEEP: a port is a steps file of rust/ports/steps/; its first step names its original (a crymbleui app, from
# host/) and, for a twin of spec/twins/ that does not run itself, its App class: `original <path> [<class>]`. Make
# needs it before the tool is compiled (the wrapper requires it), so `original` reads that one line; the tool, the
# language's one reader, refuses to play when it reads the line otherwise
STEPS := ../rust/ports/steps
PORTS := $(basename $(notdir $(wildcard $(STEPS)/*.steps)))
original = $(shell sed -n '/^[[:space:]]*\(\#.*\)\{0,1\}$$/d; s/^original //p; q' $(STEPS)/$(1).steps)
GOLDEN := $(OUT)/golden

# one compile at a time (the machine's rule), and every port's golden program is compiled from one wrapper file
.NOTPARALLEL:
.SECONDEXPANSION:

.PHONY: lib golden all
all: lib golden
lib: $(OUT)/libcrymbleui.a $(OUT)/libcrymbleui.stamp $(OUT)/libcrymbleui.vocab
golden: $(foreach p,$(PORTS),$(GOLDEN)/$(p)/done)

$(CRYMBLEUI):
	shards install
# in a fresh checkout crymbleui's shard.yml (a prerequisite of the library) comes with the install
$(CRYMBLEUI)/shard.yml: | $(CRYMBLEUI)

# the library and its link line: one compile
$(OUT)/libcrymbleui.a: $(SOURCES) tools/compile.sh | $(CRYMBLEUI)
	@mkdir -p $(OUT)
	$(CRYSTAL_ENV) sh tools/compile.sh library $(OUT)/crymbleui $(MODE) $(LIBFLAGS) > $(OUT)/build.log 2>&1 || { cat $(OUT)/build.log; exit 1; }
	grep -E '^cc ' $(OUT)/build.log | sed 's|$$| $(addprefix -L,$(SFML))|' > $(OUT)/libcrymbleui.link
	@test -s $(OUT)/libcrymbleui.link || { echo "no link line in $(OUT)/build.log"; exit 1; }
	@! nm -u $(OUT)/crymbleui.o | grep -E ' (lib)?iconv(_open|_close)?$$' || { echo "$(OUT)/crymbleui.o calls iconv (above): \
	  the library is compiled without it (tools/compile.sh); an encoding call (String#encode, IO#set_encoding) brought it back"; exit 1; }
	rm -f $@ && ar rcs $@ $(OUT)/crymbleui.o && rm $(OUT)/crymbleui.o

$(OUT)/libcrymbleui.stamp: $(OUT)/libcrymbleui.a
	echo "$(PROFILE) $$(sha256sum < $< | cut -c1-16)" > $@

$(OUT)/libcrymbleui.vocab: $(SOURCES) tools/dump.cr tools/compile.sh | $(CRYMBLEUI)
	@mkdir -p $(OUT)
	$(CRYSTAL_ENV) sh tools/compile.sh dump $(OUT)/dump $(MODE) > $(OUT)/dump.log 2>&1 || { cat $(OUT)/dump.log; exit 1; }
	$(RUN) $(OUT)/dump > $@.part && mv $@.part $@

# a port's goldens: its original, unchanged, compiled under tools/golden.cr (a wrapper of two requires; for a twin a
# third line, its run) and played by the steps file. One wrapper file for every port, so the compiler's cache stays warm
# (its requires are relative: it sits three directories below host/, in bin/<profile>/golden/). It is compiled in the
# crymbleui checkout, as crymbleui builds its apps, so a path an original reads at compile time is crymbleui's
# (`embed_image("tutorials/crystal_logo.png")`), and its goldens depend on each file its `embed_image` calls name, as
# the original spells them; the requires resolve as from host/ (host/lib first). The source is read token by token
# (a call, a string, a comment to the end of its line), so a call inside a comment or a string names no file
embedded = $(addprefix $(CRYMBLEUI)/,$(shell grep -oE 'embed_image\("([^"\\]|\\.)*"\)|"([^"\\]|\\.)*"|\#.*' $(1) | sed -n 's/^embed_image("\(.*\)")$$/\1/p'))
# A twin of spec/twins/ also depends on the files of the specs it can require (the other twins: custom.cr's widgets)
twin_files = $(if $(filter spec/twins/%,$(1)),$(wildcard spec/twins/*.cr spec/support/*.cr))
# what a port's goldens are made from beside its steps file, its original and the library: the tool, a twin's specs,
# the embedded files. The goldens carry a copy of each (`inputs/<path>`), and the sweep calls them stale when one
# differs from its file
inputs = tools/golden.cr $(call twin_files,$(1)) $(call embedded,$(1))
# The original's standard error is kept (golden/stderr.log, the last port's) and shown: a contract warning crymbleui
# logs there (`[..._CONTRACT] ..`) fails the port's goldens unless tools/golden_warnings.txt lists it with a reason.
# a STATIC pattern rule: a prerequisite that neither exists nor can be made (an embedded file the checkout lacks)
# fails, naming it; under a plain pattern rule make would drop the rule and take an existing `done` as up to date
$(foreach p,$(PORTS),$(GOLDEN)/$(p)/done): $(GOLDEN)/%/done: $(STEPS)/%.steps $$(firstword $$(call original,$$*)) $$(call inputs,$$(firstword $$(call original,$$*))) $(SOURCES) $(OUT)/libcrymbleui.stamp | $(CRYMBLEUI)
	rm -f $@
	@test -n "$(firstword $(call original,$*))" || { echo "$<: its first step is not \`original <path>\`"; exit 1; }
	@mkdir -p $(@D)
	printf 'require "%s"\nrequire "%s"\n' ../../../tools/golden.cr ../../../$(firstword $(call original,$*)) > $(GOLDEN)/main.cr
	$(if $(word 2,$(call original,$*)),printf 'CrymbleUI.run(%s.new)\n' $(word 2,$(call original,$*)) >> $(GOLDEN)/main.cr)
	cd $(CRYMBLEUI) && CRYSTAL_PATH=$(abspath lib):$$($(CRYSTAL) env CRYSTAL_PATH | sed 's/^lib://') $(CRYSTAL) build $(abspath $(GOLDEN)/main.cr) $(MODE) -o $(abspath $(GOLDEN)/golden) > $(abspath $(GOLDEN)/build.log) 2>&1 || { cat $(abspath $(GOLDEN)/build.log); exit 1; }
	$(RUN) $(GOLDEN)/golden $< $(@D) '$(call original,$*)' 2> $(GOLDEN)/stderr.log; s=$$?; cat $(GOLDEN)/stderr.log >&2; test $$s = 0 \
	  && sh tools/golden_warnings.sh $* $(GOLDEN)/stderr.log && cp $(OUT)/libcrymbleui.stamp $(@D)/library \
	  && mkdir $(@D)/inputs && cp --parents $(call inputs,$(firstword $(call original,$*))) $(@D)/inputs/ && touch $@
