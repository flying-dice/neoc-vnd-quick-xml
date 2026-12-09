# quick_xml for neoc

[![Live CI status](https://github.com/flying-dice/neoc-vnd-quick-xml/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/flying-dice/neoc-vnd-quick-xml/actions/workflows/ci.yml)

<a href="https://github.com/flying-dice/neoc-vnd-quick-xml/actions/workflows/ci.yml">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/flying-dice/neoc-vnd-quick-xml/metrics/dashboard.dark.svg">
    <img alt="Module health dashboard: feature coverage, unit coverage and benchmark timings from CI" src="https://raw.githubusercontent.com/flying-dice/neoc-vnd-quick-xml/metrics/dashboard.light.svg" width="420">
  </picture>
</a>

The dashboard image is read from this repository's dedicated `metrics` branch. That branch is written by the shared
NeoC metrics publisher (upstream NeoC PR #127), which is not released yet, so the image is pending and may not load
until it is integrated; this README carries no metrics of its own. The CI badge above is live. Feature coverage
measures Rust source lines executed through the Gherkin `.feature` files against the instrumented module, unit
coverage measures the same lines through the Rust unit tests, and the benchmark times this module against the
reference in [`bench/kit.toml`](bench/kit.toml).

XML text in and out for [neoc](https://github.com/flying-dice/neoc), as a native module over the
[`quick-xml`](https://github.com/tafia/quick-xml) crate. It is the `vnd:quick_xml` module of earlier neoc releases,
with the same four functions and the same typed errors. It ships as a shared library (`neoc-quick_xml.so`, `.dylib` on
macOS) that neoc loads with `require("@quick_xml")` once the script is granted `quick_xml`; nothing is linked into neoc.
Its old linked-crate source is recoverable from this repository's history (see
[Recovered from history](#recovered-from-history)); the `_legacy/` folder is gone from the current tree.

```luau
local quick_xml = require("@quick_xml")   -- an alias for the library, see "Get the library"
local doc = assert(quick_xml.decode_string('<user id="7"><name>ada</name><tag>a</tag><tag>b</tag></user>')) :: any
assert(doc["@id"] == "7" and doc.name == "ada" and doc.tag[2] == "b")
print(quick_xml.encode({ ["@id"] = "7", name = "ada" }, { root = "user" }))   -- <user id="7"><name>ada</name></user>
```

## The API

| Function                             | Rust equivalent                                    |
|--------------------------------------|----------------------------------------------------|
| `decode(reader)`                     | `quick_xml::de::from_str` on all of the reader     |
| `decode_string(text)`                | `quick_xml::de::from_str`                          |
| `encode(value, options?)`            | `quick_xml::se::to_string_with_root`               |
| `encode_to(value, writer, options?)` | `quick_xml::se::to_string_with_root`, written out  |

The declarations are in [`types/quick_xml.d.luau`](types/quick_xml.d.luau).

An element is a table: a child element is a key, an attribute a key that starts with `@`, text beside children the key
`$text`. An element that holds only text is that text, and elements of one name that repeat are a list. The root
element's name is not kept. All text is text: `<age>30</age>` is `"30"`.

- Elements of one name that repeat decode to a list (marked as a neoc array), so a list that was encoded reads back.
- `encode` takes the root element's name as the option `root` (default `"root"`), and a document is a table with string
  keys: a scalar or a list as the whole value is raised as a wrong argument. Elements are written with their keys in
  order, attributes and text first, whatever order the table holds them in. A number is written as the text of its
  value.
- An empty element or attribute name (or root) is an error.
- A failure is a typed error returned as `nil, err`, whose `kind` is stable: `DecodeError` is `syntax`, `unexpected_eof`,
  `too_deep` (with `max_depth`, 128), `invalid_utf8` (with `offset`, how many bytes are valid UTF-8) or `unsupported`
  (with `reason`); `EncodeError` is `unsupported` (with `reason`). `decode` adds `io` (`reason`) to the decode kinds,
  and `encode_to` adds it to the encode kinds. Every error also has `message` and `op`.
- A value that XML has no form for is `unsupported`: a function, thread, buffer or userdata, a number that is not
  finite, a key that is not an XML name, a table that contains itself, or nesting past 127 levels (what `decode_string`
  reads back, with the root). A document nested past 128 levels is refused as `too_deep`, never overflowed.
- A wrong argument (`decode_string(42)`, `encode("text")`, an option that does not exist) is raised, naming the argument.
- `decode(reader)` takes a `std:io` `Reader` as `@neoc/io` hands it to a script and calls `reader:read_all()`, which
  gives the bytes (a string or a buffer); any value with that method does as well (a table of Luau functions, for a
  custom source). `encode_to(value, writer)` calls `writer:write(data)` once, with the XML, on a `std:io` `Writer` or
  any value with that method, which must return `true` as a `Writer` does. A method that returns `nil` (or `false`)
  and an error is an `io` error whose `reason` is the error's `message` (or the text it returned); one that raises, or
  gives neither bytes (or `true`) nor an error, is an `io` error too. Nothing is written when the value cannot be
  encoded.
- What follows the first root element in a text is not read, as `quick-xml` does not read it.

### What differs from the linked `vnd:quick_xml`

A native module is not the linked crate, and the differences are the ones the native ABI forces. Callers change
`require("vnd:quick_xml")` to `require("@quick_xml")` through a `.luaurc` alias, and grant `quick_xml`.

| linked `vnd:quick_xml` | this module |
|---|---|
| a value that is not plain data (a function, a buffer anywhere inside) was **raised** as a wrong argument | returned as `nil, err` with `kind = "unsupported"` (as is nesting past 127 levels); a document that is not a table with string keys is still raised |
| `decode` and `encode_to` took only `std:io`'s `Reader` and `Writer` (`reader:remaining()`, `writer:write_all()`) and refused anything else | the same two userdata through `read_all()` and `write(data)`, and any value with those methods |
| a script's table was read through mlua's serde conversion | read where it lies on the Lua stack through neoc's serde bridge; a number that is not finite (NaN, an infinity) is `unsupported` |
| module name `vnd:quick_xml` | library name `quick_xml`, required as `@quick_xml` through an alias |

A native module cannot yield, so `decode` and `encode_to` call the reader's and writer's methods to completion before
they return. Nothing else about the four functions waits.

A native module has the process's full power, so it is granted by its library name (`--allow quick_xml`, or
`{ "allow": ["quick_xml"] }` in `neoc.json`) and a script that holds the grant can do anything the process can. Give it
to the apps that need XML and no others, and trust where the file came from (the `.sha256` checks the archive against
its download, not its publisher).

## Get the library

Each release has one archive per machine, with a `.sha256` next to it. Download it once per machine, into a `native/`
folder in your project:

| machine | `t` | `e` |
|---|---|---|
| Linux x86-64 | `x86_64-unknown-linux-gnu` | `so` |
| Linux arm64 | `aarch64-unknown-linux-gnu` | `so` |
| macOS arm64 | `aarch64-apple-darwin` | `dylib` |
| macOS x86-64 | `x86_64-apple-darwin` | `dylib` |

**Not yet released.** The repository had no releases before this port (and so no older assets to keep); the first one
is `v0.1.0`, cut by tagging `v0.1.0` (Cargo.toml's version) on `main`. Until it exists the commands below have nothing to
download; build from source (see [Develop](#develop)). Once released:

```sh
v=0.1.0 t=x86_64-unknown-linux-gnu e=so   # your machine's row
a=neoc-quick_xml-$v-$t.tar.gz
u=https://github.com/flying-dice/neoc-vnd-quick-xml/releases/download/v$v
curl -fsSLO "$u/$a" && curl -fsSLO "$u/$a.sha256" && shasum -a 256 -c "$a.sha256" &&
  mkdir -p native && tar xzf "$a" -C native "neoc-quick_xml.$e" "types/quick_xml.d.luau" &&
  mv "native/neoc-quick_xml.$e" "native/quick_xml.$e" && rm "$a" "$a.sha256"
```

Nothing is unpacked unless both downloads succeed and `shasum` prints `OK`. Alias the library in your project's
`.luaurc` (`{ "aliases": { "quick_xml": "./native/quick_xml" } }`), require it as `require("@quick_xml")`, and grant it
by its library name, in the project's `neoc.json` (`{ "allow": ["quick_xml"] }`) or on the command line:
`neoc run --allow quick_xml main.luau`. To read from or write to a `std:io` stream the script also needs `@neoc/io`
(`--allow quick_xml,@neoc/io`). Don't commit `native/`. Native modules aren't supported on Windows.
[NeoC's native-modules guide for v0.3.0](https://github.com/flying-dice/neoc/blob/v0.3.0/_docs/native-modules/neoc.md)
has the rest.

The archive's declarations, now at `native/types/quick_xml.d.luau`, declare `require("quick_xml")` only, so luau-lsp
rejects `require("@quick_xml")` with them as they are. Leave that file as it is and give luau-lsp a copy that also
accepts the alias, in place of it:

```sh
awk '{ print } $0 == "declare require: ((path: \"quick_xml\") -> quick_xml)" { printf "\t& ((path: \"@quick_xml\") -> quick_xml)\n" }' \
  native/types/quick_xml.d.luau > quick_xml.alias.d.luau
```

## Release

A release is NeoC's reusable [`native-module-release.yml@v0.3.0`](.github/workflows/release.yml): for Linux x86-64 and
arm64 and macOS arm64 and x86-64 it builds the library, checks it with that release's neoc, packages
`neoc-quick_xml-<version>-<target>.tar.gz` (the library, `types/quick_xml.d.luau`, `manifest.json`) and its `.sha256`,
specs each unpacked archive, and on a tag `v<version>` (Cargo.toml's) attaches them to the GitHub release. Running
`release.yml` by hand against `main` is a packaging rehearsal that publishes nothing. A release keeps every earlier one:
assets are never replaced, and the next one is the next unused `v<version>`.

## Develop

Every check runs in the neoc module kit, the image of the NeoC version this module builds against, from the repository
root. It builds what it tests and writes reports to `bench/out/`:

```sh
kit() { docker run --rm -v "$PWD:/work" -v neoc-vnd-quick-xml-kit-cache:/cache -v "$LUTE:/usr/local/bin/lute:ro" -e LUTE=/usr/local/bin/lute \
  ghcr.io/flying-dice/neoc-module-kit:0.3.0 "$@"; }   # LUTE: a Lute v1.0.0 release binary, for the Lute reference
kit doctor --strict             # the pins and the DRY rules, as CI checks them; builds nothing
kit spec                        # bench against the Lute reference, then every feature against the built library
kit spec --coverage --no-bench  # feature coverage: 100% of src/ lines is the gate, through the features alone
kit coverage-units              # unit coverage: the same gate, through the unit tests alone
kit lint                        # rustfmt's default style and clippy -D warnings
kit units -- --save-baseline=before                     # instructions per call; then -- --baseline=before
```

`NEOC_REGENERATE=1 cargo test --no-default-features --lib` rewrites the declarations after an API change. Use a Linux
Docker (on Windows, through WSL): native modules do not build for Windows. The stories are in [`features/`](features),
their steps in [`tests/spec.rs`](tests/spec.rs), the unit tests in [`src/lib_tests.rs`](src/lib_tests.rs) and
[`src/document_tests.rs`](src/document_tests.rs), and the bench operations in [`bench/bench.lua`](bench/bench.lua) (the
module, under neoc) and [`bench/bench.lute.luau`](bench/bench.lute.luau) (the reference, under Lute), over the
documents in [`bench/workloads.lua`](bench/workloads.lua). The bench compares what the two sides produce, so a result
that differs fails it.

**About the bench's reference.** Lute v1.0.0 and OpenResty ship no XML library, and no published pure-Lua XML library
is pinned here, so the reference is a small pure-Luau reader and writer in
[`bench/bench.lute.luau`](bench/bench.lute.luau), written for this bench: it handles the documents of
`workloads.lua` (elements, attributes, text, entities, CDATA, repeated elements), not XML in general. It is a floor to
measure against, not a claim about any published library.

Two agent skills come with the repository (`git clone --recurse-submodules`, or `git submodule update --init` in a
clone), linked for Claude Code from `.claude/skills/`: [neoc-module-dev](.agents/skills/neoc-module-dev/SKILL.md) and
[fd-build](.agents/skills/fd-build/SKILL.md).

## NeoC version

This module builds against NeoC v0.3.0, pinned in four places that the kit refuses to see differ: `neoc-module` and
`neoc-module-spec` in `Cargo.toml` (`tag = "v0.3.0"`, locked in `Cargo.lock`), `ci.yml` (`native-module-ci.yml@v0.3.0`
with `neoc: 0.3.0`), `release.yml` (`native-module-release.yml@v0.3.0` with `neoc: 0.3.0`) and the kit image (`:0.3.0`).
To move to a newer NeoC, change all of them together and run `cargo update -p neoc-module -p neoc-module-spec`.

## Recovered from history

The linked-crate module this one replaces lived in `src/lib.rs` until commit `f3a57a0` ("Move everything into
`_legacy`"), and in `_legacy/` after it, where it was deleted once this port passed its checks. Recover it with:

```sh
git show f3a57a0:_legacy/src/lib.rs      # the module, with its unit tests
git show f3a57a0:_legacy/Cargo.toml      # its crate
git show f3a57a0^:src/lib.rs             # the same source before the move
```

## Licence

MIT or Apache-2.0, at your option, as NeoC: [LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE).
