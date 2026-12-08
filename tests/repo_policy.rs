// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! Repository policy checks that run with `cargo test` (ADR-0019, ADR-0020,
//! ADR-0021, ADR-0022, ADR-0040, ADR-0043, ADR-0044, ADR-0045, ADR-0048).
//! The Python scripts in scripts/ check the same things in more detail.

use std::fs;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn read(p: impl AsRef<Path>) -> String {
    let p = root().join(p);
    fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

const MANIFESTS: &[&str] = &[
    "Cargo.toml",
    "crates/occur-icu/Cargo.toml",
    "crates/occur-cli/Cargo.toml",
    "crates/occur-ffi/Cargo.toml",
    "crates/occur-bindings-core/Cargo.toml",
    "crates/occur-py/Cargo.toml",
    "crates/occur-wasm/Cargo.toml",
    "fuzz/Cargo.toml",
];

/// SHA-256 (FIPS 180-4), so the LICENSE check compares bytes without a
/// dependency.
fn sha256(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&((data.len() as u64) * 8).to_be_bytes());
    for chunk in msg.chunks(64) {
        let mut w = [0u32; 64];
        for t in 0..16 {
            w[t] = u32::from_be_bytes(chunk[4 * t..4 * t + 4].try_into().unwrap());
        }
        for t in 16..64 {
            let s0 = w[t - 15].rotate_right(7) ^ w[t - 15].rotate_right(18) ^ (w[t - 15] >> 3);
            let s1 = w[t - 2].rotate_right(17) ^ w[t - 2].rotate_right(19) ^ (w[t - 2] >> 10);
            w[t] = w[t - 16]
                .wrapping_add(s0)
                .wrapping_add(w[t - 7])
                .wrapping_add(s1);
        }
        let mut v = h;
        for t in 0..64 {
            let s1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
            let ch = (v[4] & v[5]) ^ (!v[4] & v[6]);
            let t1 = v[7]
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[t])
                .wrapping_add(w[t]);
            let s0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
            let maj = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
            let t2 = s0.wrapping_add(maj);
            v = [
                t1.wrapping_add(t2),
                v[0],
                v[1],
                v[2],
                v[3].wrapping_add(t1),
                v[4],
                v[5],
                v[6],
            ];
        }
        for (a, b) in h.iter_mut().zip(v) {
            *a = a.wrapping_add(b);
        }
    }
    h.iter().map(|x| format!("{x:08x}")).collect()
}

/// SHA-256 of the Apache License 2.0 text from
/// https://www.apache.org/licenses/LICENSE-2.0.txt (ADR-0022), also recorded
/// in LICENSE.sha256.
const APACHE_SHA256: &str = "cfc7749b96f63bd31c3c42b5c471bf756814053e847c10f3eb003417bc523d30";

#[test]
fn sha256_known_answers() {
    // FIPS 180-4 test vectors.
    assert_eq!(
        sha256(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        sha256(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(
        sha256(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
        "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
    );
}

#[test]
fn license_files_are_the_canonical_texts() {
    // ADR-0022, ADR-0051: `.gitattributes` marks `LICENSE*` `-text`, so its
    // bytes are never rewritten; compare the raw file.
    let license = fs::read(root().join("LICENSE")).unwrap();
    assert_eq!(license.len(), 11358);
    assert_eq!(
        sha256(&license),
        APACHE_SHA256,
        "LICENSE differs from the Apache text"
    );
    assert_eq!(
        read("LICENSE.sha256"),
        format!("{APACHE_SHA256}  LICENSE\n")
    );
    // Packaged crates and the Python sdist carry byte-identical copies.
    for c in [
        "occur-bindings-core",
        "occur-cli",
        "occur-ffi",
        "occur-icu",
        "occur-py",
        "occur-wasm",
    ] {
        assert_eq!(
            fs::read(root().join(format!("crates/{c}/LICENSE"))).unwrap(),
            license,
            "{c}"
        );
    }
    assert!(!root().join("NOTICE").exists());
    for m in MANIFESTS {
        let c = read(m);
        assert!(c.lines().any(|l| l == "license = \"Apache-2.0\""), "{m}");
        assert!(c.lines().any(|l| l == "authors = [\"Deep Mehta\"]"), "{m}");
    }
}

#[test]
fn msrv_and_bench_harness() {
    // One MSRV, 1.88, for every crate; no pinned toolchain.
    let c = read("Cargo.toml");
    for m in &MANIFESTS[0..6] {
        assert!(
            read(m).lines().any(|l| l == "rust-version = \"1.88\""),
            "{m}"
        );
    }
    assert!(!root().join("rust-toolchain.toml").exists());
    assert!(c.contains("harness = false"));
    assert!(!c.contains("criterion"));
    assert!(c.contains("tzdb-bundle-always"));
    assert!(c.contains("default-features = false"));
    assert!(read("src/lib.rs").contains("#![cfg_attr(not(feature = \"std\"), no_std)]"));
}

#[test]
fn no_std_features_and_bundled_tzdb() {
    // ADR-0002 and ADR-0040 (amended): the bundled tzdb is the
    // `bundled-tzdb` feature, on by default and implied by `std`, so only a
    // no_std build can leave it out; occur-icu is no_std + alloc with an
    // opt-in `std`. The builds themselves run in CI (`no-std` job).
    let c = read("Cargo.toml");
    let line = |key: &str| {
        c.lines()
            .find(|l| l.starts_with(key))
            .unwrap_or_else(|| panic!("{key} in Cargo.toml"))
            .to_string()
    };
    assert_eq!(line("default = "), r#"default = ["std", "bundled-tzdb"]"#);
    assert!(line("std = ").contains("\"bundled-tzdb\""));
    assert!(line("bundled-tzdb = ").contains("jiff/tzdb-bundle-always"));
    let icu = read("crates/occur-icu/Cargo.toml");
    assert!(icu.lines().any(|l| l == "default = []"));
    assert!(icu.lines().any(|l| l == r#"std = ["occur/std"]"#));
    let src = read("crates/occur-icu/src/lib.rs");
    assert!(src.lines().any(|l| l == "#![no_std]"));
    assert!(
        src.lines()
            .filter(|l| !l.trim_start().starts_with("//"))
            .all(|l| !l.contains("std::")),
        "occur-icu code uses core:: and alloc:: only"
    );
    // Default features keep the version string.
    assert!(!occur::tz::tzdb_version().is_empty());
}

#[test]
fn vendoring_is_opt_in() {
    // ADR-0020: a fresh clone builds with plain cargo; the vendored source
    // replacement only applies through --config.
    assert!(!root().join(".cargo/config.toml").exists());
    let cfg = read(".cargo/config.vendored.toml");
    assert!(
        cfg.lines()
            .any(|l| l == "replace-with = \"vendored-sources\"")
    );
    assert!(cfg.lines().any(|l| l == "directory = \"vendor\""));
    let ignore: Vec<String> = read(".gitignore")
        .lines()
        .filter(|l| !l.starts_with('#'))
        .map(str::to_string)
        .collect();
    for p in [
        "/vendor/",
        "/fuzz/corpus/",
        "/fuzz/artifacts/",
        "/docs/book/book/",
        "/target",
    ] {
        assert!(ignore.iter().any(|l| l == p), ".gitignore lacks {p}");
    }
    assert!(
        root()
            .join("fuzz/seeds/expand/timeout-a40a7ea969619416cf59b916b493b7761bb9ef90")
            .is_file(),
        "the fixed expand timeout must be a committed seed"
    );
    assert!(root().join("Cargo.lock").is_file());
    assert!(root().join("fuzz/Cargo.lock").is_file());
}

#[test]
fn every_adr_is_indexed_and_linked() {
    let index = read("docs/adr/README.md");
    let mut n = 0;
    for e in fs::read_dir(root().join("docs/adr")).unwrap() {
        let name = e.unwrap().file_name().to_string_lossy().into_owned();
        if name.len() > 5 && name[..4].chars().all(|c| c.is_ascii_digit()) && &name[..4] != "0000" {
            assert!(
                index.contains(&name),
                "{name} missing from docs/adr/README.md"
            );
            n += 1;
        }
    }
    assert!(n >= 63, "expected at least 63 ADRs, found {n}");
    assert!(root().join("docs/adr/0000-template.md").is_file());
}

#[test]
fn reports_are_generated_not_typed() {
    for (f, marker) in [
        ("docs/CONFORMANCE.md", "scripts/conformance.sh"),
        ("docs/BENCHMARKS.md", "cargo bench"),
        ("docs/DESIGN.md", "tools/build_docs.py"),
    ] {
        assert!(
            read(f).contains(marker),
            "{f} does not say how it was generated"
        );
    }
}

/// Benchmark docs record the measured Apple Silicon Mac strict run, with no
/// stale pending notices, retired Linux VM numbers, or hype wording.
#[test]
fn benchmarks_are_measured_not_pending() {
    for f in [
        "docs/BENCHMARKS.md",
        "docs/reference/benchmarks.md",
        "docs/benchmark-rrule.md",
        "docs/reference/README.md",
        "docs/migration/rust-rrule.md",
    ] {
        let text = read(f);
        assert!(!text.contains("pending: Mac strict run"), "{f}");
        assert!(!text.contains("OPENCODE_BENCH_MAC.md"), "{f}");
    }
    assert!(read("docs/BENCHMARKS.md").contains("arm64"));
    assert!(read("docs/benchmark-rrule.md").contains("measured (Mac strict run)"));
    assert!(!root().join("docs/verification/bench-rrule.txt").exists());
    let mut docs = vec![
        "README.md".to_string(),
        "src/lib.rs".to_string(),
        "crates/occur-icu/README.md".to_string(),
        "crates/occur-cli/README.md".to_string(),
        "crates/occur-py/README.md".to_string(),
        "crates/occur-wasm/README.md".to_string(),
        "crates/occur-ffi/README.md".to_string(),
    ];
    for dir in ["docs", "docs/reference", "docs/migration", "docs/recipes"] {
        for e in std::fs::read_dir(root().join(dir)).unwrap() {
            let name = e.unwrap().file_name().to_string_lossy().into_owned();
            if name.ends_with(".md") {
                docs.push(format!("{dir}/{name}"));
            }
        }
    }
    for f in &docs {
        let text = read(f);
        let lower = text.to_lowercase();
        for banned in [
            "neoverse",
            "earlier run (not apple silicon)",
            "µs",
            "faster",
            "the ranking held on x86",
        ] {
            assert!(!lower.contains(banned), "{f} contains {banned:?}");
        }
    }
}

#[test]
fn rfc_texts_are_vendored() {
    for f in [
        "spec/rfc5545.txt",
        "spec/rfc7529.txt",
        "spec/rfc7265.txt",
        "spec/rfc6321.txt",
        "spec/errata-rfc5545.txt",
        "spec/errata-rfc7529.txt",
        "spec/errata-rfc7265.txt",
        "spec/errata-rfc6321.txt",
    ] {
        assert!(root().join(f).is_file(), "{f}");
    }
    assert!(read("spec/rfc5545.txt").contains("Request for Comments: 5545"));
}

/// The README's AI disclosure, in full (review item 7: no substring check).
/// The sentence comes from the one constant `AI_DISCLOSURE` in
/// scripts/gen_readme_examples.py, which also generates the README block.
const AI_SECTION: &str = "## AI-assisted development

<!-- BEGIN GENERATED: ai-disclosure -->
{sentence}
<!-- END GENERATED: ai-disclosure -->
";

/// The value of `AI_DISCLOSURE = "..."` in scripts/gen_readme_examples.py.
fn ai_disclosure() -> String {
    let g = read("scripts/gen_readme_examples.py");
    let line = g
        .lines()
        .find(|l| l.starts_with("AI_DISCLOSURE = \""))
        .expect("scripts/gen_readme_examples.py lacks AI_DISCLOSURE");
    let v = &line["AI_DISCLOSURE = \"".len()..];
    v.strip_suffix('"')
        .expect("AI_DISCLOSURE is one quoted line")
        .to_string()
}

/// The text of one `## ` section of README.md, heading included.
fn readme_section(readme: &str, heading: &str) -> String {
    let start = readme
        .find(heading)
        .unwrap_or_else(|| panic!("README lacks {heading}"));
    let rest = &readme[start..];
    let end = rest[heading.len()..]
        .find("\n## ")
        .map(|i| i + heading.len() + 1)
        .unwrap_or(rest.len());
    rest[..end].trim_end().to_string() + "\n"
}

#[test]
fn readme_disclosure_is_complete() {
    // Text files are LF in every checkout (`.gitattributes`, ADR-0051).
    let r = read("README.md");
    let sentence = ai_disclosure();
    assert_eq!(sentence, "AI assistance was used in building this project.");
    assert_eq!(
        readme_section(&r, "## AI-assisted development"),
        AI_SECTION.replace("{sentence}", &sentence)
    );
    assert_eq!(r.matches("## AI-assisted development").count(), 1);
}

#[test]
fn readme_names_copyright_holder() {
    let r = read("README.md");
    assert!(r.contains("Copyright (C) 2026 Deep Mehta. Licensed under the"));
    assert!(
        !read("crates/occur-py/pyproject.toml")
            .lines()
            .any(|l| l.contains("maintainers"))
    );
    assert!(
        !read("crates/occur-wasm/package.json")
            .lines()
            .any(|l| l.contains("maintainers"))
    );
    assert!(
        read(".github/CODEOWNERS")
            .lines()
            .any(|l| l == "* @candavere")
    );
}

#[test]
fn readme_license_table_header() {
    let table = read("THIRD_PARTY_LICENSES.md");
    assert!(
        table
            .lines()
            .any(|l| l == "| Crate | Version | License (as declared) | Permissive-compatible |")
    );
    // Every crate row was judged compatible by scripts/third_party_licenses.py.
    // The "Vendored data files" table after the crate tables (build step 5)
    // names files, not crates, and has its own columns.
    let crates = table
        .split("\n## Vendored data files")
        .next()
        .expect("crate tables");
    assert!(table.contains("\n## Vendored data files\n"));
    assert!(table.contains("| `spec/cldr-calendar.xml` | Unicode, Inc."));
    let rows: Vec<&str> = crates
        .lines()
        .filter(|l| l.starts_with("| ") && !l.starts_with("| Crate"))
        .collect();
    assert!(rows.len() > 20, "{} rows", rows.len());
    assert!(
        rows.iter().all(|l| l.ends_with("| yes |")),
        "a crate needs license review"
    );
}

/// ADR-0022, S4: no first-party file names a reciprocal license family:
/// any of its SPDX ids (the plain, lesser and network variants, any version,
/// `-only` or `-or-later`), its full names, or the word for the kind,
/// matched case-insensitively. The only exceptions are `spec/` (IETF texts)
/// and the dependency rows of THIRD_PARTY_LICENSES.md and its book copy
/// (one dependency offers such a license as one choice among permissive
/// ones). The patterns are assembled from pieces so this test does not
/// match itself.
#[test]
fn no_other_license_is_named() {
    let words = [
        concat!("g", "pl"),
        concat!("gnu general ", "public"),
        concat!("gnu lesser ", "general"),
        concat!("gnu library ", "general"),
        concat!("aff", "ero"),
        concat!("copy", "left"),
    ];
    let skip_dirs = [
        "target",
        "vendor",
        ".git",
        "spec",
        "corpus",
        "artifacts",
        "node_modules",
        "__pycache__",
        "pkg",
        "book",
        "dist",
        // conformance/v1/.cache: MPL-2.0 sets fetched by fetch_mpl.py,
        // gitignored and never committed.
        ".cache",
    ];
    let tables = [
        "THIRD_PARTY_LICENSES.md",
        "docs/book/src/THIRD_PARTY_LICENSES.md",
    ];
    let mut found = Vec::new();
    let mut stack = vec![root()];
    while let Some(dir) = stack.pop() {
        for e in fs::read_dir(&dir).unwrap() {
            let p = e.unwrap().path();
            let rel = p
                .strip_prefix(root())
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            if p.is_dir() {
                let name = p.file_name().unwrap().to_string_lossy().to_string();
                // docs/book/src is generated but checked in; only the HTML
                // output (docs/book/book) is skipped.
                if !skip_dirs.contains(&name.as_str()) || rel == "docs/book" {
                    stack.push(p);
                }
                continue;
            }
            let Ok(text) = fs::read_to_string(&p) else {
                continue;
            };
            for (i, line) in text.lines().enumerate() {
                let l = line.to_lowercase();
                if !words.iter().any(|w| l.contains(w)) {
                    continue;
                }
                if tables.contains(&rel.as_str())
                    && line.starts_with("| ")
                    && line.ends_with("| yes |")
                {
                    continue;
                }
                found.push(format!("{rel}:{}: {line}", i + 1));
            }
        }
    }
    assert!(
        found.is_empty(),
        "another license is named:\n{}",
        found.join("\n")
    );
}

/// ADR-0050: README output and counts are generated, the banner exists in
/// both colour schemes, and the leak and link checks are present.
#[test]
fn readme_blocks_are_generated() {
    let r = read("README.md");
    let t = read("docs/testing.md");
    // A-PD 2: the DST, fold and RSCALE blocks moved to the Guide and the
    // quick CLI block to Common tasks; the README keeps `occur next`.
    let c = read("docs/common-tasks.md");
    let g = read("docs/guide.md");
    for (file, text, name) in [
        ("README.md", &r, "next-cli"),
        ("README.md", &r, "python-quickstart"),
        ("README.md", &r, "js-quickstart"),
        ("README.md", &r, "c-quickstart"),
        ("README.md", &r, "ai-disclosure"),
        ("docs/common-tasks.md", &c, "quick-cli"),
        ("docs/guide.md", &g, "dst-gap"),
        ("docs/guide.md", &g, "fold"),
        ("docs/guide.md", &g, "rscale"),
        ("docs/testing.md", &t, "verification"),
    ] {
        let begin = format!("<!-- BEGIN GENERATED: {name} -->");
        let end = format!("<!-- END GENERATED: {name} -->");
        let (b, e) = (text.find(&begin), text.find(&end));
        assert!(
            matches!((b, e), (Some(b), Some(e)) if b < e),
            "{file} lacks generated block {name}"
        );
    }
    let banner = "docs/assets/occur-banner.svg";
    assert!(r.contains(banner), "README does not use {banner}");
    let svg = read(banner);
    assert!(svg.contains("SPDX-License-Identifier: Apache-2.0"));
    assert!(!svg.contains("http://") || svg.matches("http://").count() == 1); // only the xmlns
    assert!(!svg.contains("<image") && !svg.contains("@import"));
    for f in [
        "scripts/gen_readme_examples.py",
        "scripts/leak_scan.py",
        "scripts/check_links.sh",
        "scripts/relpaths.py",
        "tools/gen_banner.py",
        "CONTRIBUTING.md",
    ] {
        assert!(root().join(f).is_file(), "{f}");
    }
}

/// ADR-0062 (S5): every script the conformance gate runs works with stock
/// macOS tools: Bash 3.2, BSD date and sed, no GNU coreutils. Comment lines
/// are skipped.
#[test]
fn gate_scripts_run_on_stock_macos() {
    let gate = read("scripts/conformance.sh");
    let mut scripts = vec![
        "scripts/conformance.sh".to_string(),
        "scripts/lib.sh".to_string(),
    ];
    for w in gate.split(|c: char| c.is_whitespace() || c == '"') {
        if w.starts_with("scripts/") && w.ends_with(".sh") && !scripts.iter().any(|s| s == w) {
            scripts.push(w.to_string());
        }
    }
    assert!(scripts.len() >= 8, "found only {scripts:?}");
    // (pattern, why): Bash 4+ builtins and syntax, GNU-only tools and flags.
    let banned: &[(&str, &str)] = &[
        ("mapfile", "Bash 4 builtin"),
        ("readarray", "Bash 4 builtin"),
        ("declare -A", "Bash 4 associative arrays"),
        ("local -n", "Bash 4.3 namerefs"),
        (",,}", "Bash 4 case conversion"),
        ("^^}", "Bash 4 case conversion"),
        ("|&", "Bash 4 pipe of stderr"),
        ("&>>", "Bash 4 append redirection"),
        ("coproc", "Bash 4 coprocesses"),
        ("%N", "GNU date nanoseconds"),
        ("sed -i", "GNU sed in-place syntax"),
        ("readlink -f", "GNU readlink"),
        ("sha256sum", "GNU coreutils"),
        ("nproc", "GNU coreutils"),
        ("grep -P", "GNU grep"),
        ("-printf", "GNU find"),
        ("xargs -r", "GNU xargs"),
    ];
    let mut bad = Vec::new();
    for s in &scripts {
        for (i, line) in read(s).lines().enumerate() {
            let code = line.trim_start();
            if code.starts_with('#') {
                continue;
            }
            for (p, why) in banned {
                if code.contains(p) {
                    bad.push(format!("{s}:{}: `{p}` ({why})", i + 1));
                }
            }
            // GNU `timeout` as a command word (not libFuzzer's -timeout=).
            if code.split_whitespace().any(|w| w == "timeout") {
                bad.push(format!("{s}:{}: `timeout` (GNU coreutils)", i + 1));
            }
        }
    }
    assert!(
        bad.is_empty(),
        "not portable to stock macOS:\n{}",
        bad.join("\n")
    );
}

/// ADR-0062: the gate and every script it runs, plus the MSRV, fuzz and
/// vendor scripts, are POSIX sh: a `#!/bin/sh` line (lib.sh is sourced and
/// has none) and none of the Bash-only syntax below. Checked on the text, so
/// it also holds on hosts whose /bin/sh is Bash.
#[test]
fn gate_scripts_are_posix_sh() {
    let gate = read("scripts/conformance.sh");
    let mut scripts: Vec<String> = [
        "scripts/conformance.sh",
        "scripts/msrv_run.sh",
        "scripts/fuzz_run.sh",
        "scripts/vendor.sh",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    for w in gate.split(|c: char| c.is_whitespace() || c == '"') {
        if w.starts_with("scripts/") && w.ends_with(".sh") && !scripts.iter().any(|s| s == w) {
            scripts.push(w.to_string());
        }
    }
    assert!(scripts.len() >= 10, "found only {scripts:?}");
    let banned: &[(&str, &str)] = &[
        ("[[", "Bash test syntax"),
        ("PIPESTATUS", "Bash array"),
        ("<(", "process substitution"),
        (">(", "process substitution"),
        ("$'", "ANSI-C quoting"),
        ("+=(", "Bash array append"),
        ("${!", "Bash indirection"),
        ("declare ", "Bash builtin"),
        ("function ", "Bash function syntax"),
        ("$BASH", "Bash variable"),
        ("pushd", "Bash builtin"),
        ("source ", "Bash builtin (use .)"),
        ("&>", "Bash redirection"),
    ];
    let mut bad = Vec::new();
    for s in &scripts {
        let text = read(s);
        if s != "scripts/lib.sh" && text.lines().next() != Some("#!/bin/sh") {
            bad.push(format!("{s}:1: not #!/bin/sh"));
        }
        for (i, line) in text.lines().enumerate() {
            let code = line.trim_start();
            if code.starts_with('#') {
                continue;
            }
            for (p, why) in banned {
                if code.contains(p) {
                    bad.push(format!("{s}:{}: `{p}` ({why})", i + 1));
                }
            }
            if code.starts_with("local ") || code.contains(" local ") {
                bad.push(format!("{s}:{}: `local` (not POSIX)", i + 1));
            }
        }
    }
    assert!(bad.is_empty(), "not POSIX sh:\n{}", bad.join("\n"));
}

/// ADR-0022: THIRD_PARTY_LICENSES.md separates runtime dependencies from
/// dev/test-only ones, and r-efi (which also offers a reciprocal license,
/// reached only through proptest's rand) is listed as dev-only.
#[test]
fn third_party_licenses_split_runtime_and_dev() {
    let t = read("THIRD_PARTY_LICENSES.md");
    let runtime = t.find("## Runtime: `occur`").expect("runtime section");
    let bindings = t
        .find("## Runtime of the experimental bindings only")
        .expect("bindings section");
    let dev = t
        .find("## Development, test, benchmark and fuzzing only")
        .expect("dev section");
    assert!(runtime < bindings && bindings < dev);
    let r_efi = t.find("| r-efi |").expect("r-efi is listed");
    assert!(r_efi > dev, "r-efi must be in the dev-only section");
    for name in ["| jiff |", "| jiff-tzdb |", "| icu_calendar |"] {
        let at = t.find(name).unwrap_or_else(|| panic!("{name} listed"));
        assert!(
            runtime < at && at < bindings,
            "{name} is a runtime dependency"
        );
    }
    for name in ["| proptest |", "| criterion |", "| rrule |", "| ical |"] {
        let at = t.find(name).unwrap_or_else(|| panic!("{name} listed"));
        assert!(at > dev, "{name} is dev-only");
    }
}

// ---- A-PD 2 and 6: the layer table and the README front door ----------

/// Leaf names of one `pub use` statement (`a::b::{C, d}` or `a::C` or
/// `a`), without `as` aliases (Occur has none).
fn use_leaves(stmt: &str) -> Vec<String> {
    let body = stmt.trim().trim_end_matches(';');
    let body = body.strip_prefix("pub use ").unwrap_or(body).trim();
    if let Some(open) = body.find('{') {
        body[open + 1..body.rfind('}').expect("closing brace")]
            .split(',')
            .map(|s| s.trim().rsplit("::").next().unwrap().to_string())
            .filter(|s| !s.is_empty())
            .collect()
    } else {
        vec![body.rsplit("::").next().unwrap().to_string()]
    }
}

/// The name an item line declares (`pub fn parse(`, `pub struct Date {`,
/// `pub const MAX: ..`), or `None` for a line that declares no item.
fn item_name(line: &str) -> Option<String> {
    let rest = line.strip_prefix("pub ")?;
    for kw in [
        "fn ", "struct ", "enum ", "trait ", "type ", "const ", "static ",
    ] {
        if let Some(r) = rest.strip_prefix(kw) {
            let end = r
                .find(|c: char| !(c.is_alphanumeric() || c == '_'))
                .unwrap_or(r.len());
            return Some(r[..end].to_string());
        }
    }
    None
}

/// Every public path of the `occur` crate, found by scanning the source
/// (A-PD 2). rustdoc's JSON output is nightly-only, so this reads
/// src/lib.rs (its `pub use` lines and inline `pub mod` blocks) and the
/// file modules it declares public, at the top level only. Items and
/// modules marked `#[doc(hidden)]` are not part of the API and are skipped.
/// The scan relies on rustfmt layout: items at column 0 of their file or
/// at the indentation of their inline module.
fn public_paths() -> Vec<String> {
    let lib = read("src/lib.rs");
    let mut paths = Vec::new();
    let mut stack: Vec<(String, usize)> = Vec::new(); // (module, depth)
    let mut depth = 0usize;
    let mut hidden = false;
    let mut hidden_depth: Option<usize> = None;
    let mut stmt: Option<String> = None;
    let module = |stack: &[(String, usize)]| {
        let mut p = String::from("occur");
        for (m, _) in stack {
            p.push_str("::");
            p.push_str(m);
        }
        p
    };
    for raw in lib.lines() {
        let line = raw.split("//").next().unwrap().trim_end();
        let t = line.trim();
        if let Some(s) = stmt.as_mut() {
            s.push(' ');
            s.push_str(t);
            if t.ends_with(';') {
                if hidden_depth.is_none() {
                    for leaf in use_leaves(s) {
                        paths.push(format!("{}::{leaf}", module(&stack)));
                    }
                }
                stmt = None;
            }
            continue;
        }
        if t.is_empty() || raw.trim_start().starts_with("//") {
            continue;
        }
        if t == "#[doc(hidden)]" {
            hidden = true;
            continue;
        }
        if t.starts_with("#[") {
            continue;
        }
        let was_hidden = std::mem::take(&mut hidden);
        if let Some(name) = t.strip_prefix("pub mod ") {
            if let Some(name) = name.strip_suffix(" {") {
                depth += 1;
                if was_hidden && hidden_depth.is_none() {
                    hidden_depth = Some(depth);
                }
                stack.push((name.to_string(), depth));
                continue;
            }
            let name = name.trim_end_matches(';');
            if !was_hidden && hidden_depth.is_none() {
                let prefix = format!("{}::{name}", module(&stack));
                let file = read(format!("src/{name}.rs"));
                let mut file_hidden = false;
                let mut fstmt: Option<String> = None;
                for l in file.lines() {
                    if let Some(s) = fstmt.as_mut() {
                        s.push(' ');
                        s.push_str(l.trim());
                        if l.trim_end().ends_with(';') {
                            if !file_hidden {
                                for leaf in use_leaves(s) {
                                    paths.push(format!("{prefix}::{leaf}"));
                                }
                            }
                            fstmt = None;
                            file_hidden = false;
                        }
                        continue;
                    }
                    if l == "#[doc(hidden)]" {
                        file_hidden = true;
                    } else if l.starts_with("pub use ") {
                        fstmt = Some(l.to_string());
                        if l.trim_end().ends_with(';') {
                            if !file_hidden {
                                for leaf in use_leaves(l) {
                                    paths.push(format!("{prefix}::{leaf}"));
                                }
                            }
                            fstmt = None;
                            file_hidden = false;
                        }
                    } else if let Some(n) = item_name(l) {
                        if !file_hidden {
                            paths.push(format!("{prefix}::{n}"));
                        }
                        file_hidden = false;
                    } else if !l.starts_with("#[") && !l.starts_with("///") {
                        file_hidden = false;
                    }
                }
            }
            continue;
        }
        if t.starts_with("pub use ") {
            if t.ends_with(';') {
                if hidden_depth.is_none() && !was_hidden {
                    for leaf in use_leaves(t) {
                        paths.push(format!("{}::{leaf}", module(&stack)));
                    }
                }
            } else {
                stmt = Some(t.to_string());
            }
            continue;
        }
        if let Some(n) = item_name(t)
            && hidden_depth.is_none()
            && !was_hidden
        {
            paths.push(format!("{}::{n}", module(&stack)));
        }
        depth += t.matches('{').count();
        let closes = t.matches('}').count();
        for _ in 0..closes {
            if stack.last().is_some_and(|(_, d)| *d == depth) {
                stack.pop();
                if hidden_depth == Some(depth) {
                    hidden_depth = None;
                }
            }
            depth -= 1;
        }
    }
    paths.sort();
    paths.dedup();
    paths
}

/// The layer a public path is in (A-PD 1): the crate root is Layer 1,
/// `occur::spec` is Layer 3, every other module is Layer 2.
fn layer_of(path: &str) -> u8 {
    let segs: Vec<&str> = path.split("::").collect();
    match segs.as_slice() {
        [_, _] => 1,
        [_, "spec", ..] => 3,
        _ => 2,
    }
}

/// A-PD 2 and 6: docs/API_LAYERS.md lists every public item of `occur`
/// exactly once, with the layer its path puts it in, and nothing else.
#[test]
fn every_public_item_is_in_the_layer_table() {
    let table = read("docs/API_LAYERS.md");
    let mut rows = Vec::new();
    let items = table.find("\n## Items\n").expect("an Items section");
    for l in table[items..].lines() {
        let Some(rest) = l.strip_prefix("| `occur::") else {
            continue;
        };
        let (path, rest) = rest.split_once("` | ").expect("| `path` | layer |");
        let layer: u8 = rest
            .split(" |")
            .next()
            .unwrap()
            .trim()
            .parse()
            .unwrap_or_else(|_| panic!("layer of occur::{path}"));
        rows.push((format!("occur::{path}"), layer));
    }
    let mut listed: Vec<&str> = rows.iter().map(|(p, _)| p.as_str()).collect();
    listed.sort();
    let before = listed.len();
    listed.dedup();
    assert_eq!(before, listed.len(), "a path is listed twice");
    let found = public_paths();
    assert!(
        found.len() > 60,
        "the scan found only {} paths",
        found.len()
    );
    let missing: Vec<&String> = found
        .iter()
        .filter(|p| !listed.contains(&p.as_str()))
        .collect();
    let extra: Vec<&&str> = listed
        .iter()
        .filter(|p| !found.iter().any(|f| f == *p))
        .collect();
    assert!(
        missing.is_empty(),
        "public items missing from docs/API_LAYERS.md: {missing:?}"
    );
    assert!(
        extra.is_empty(),
        "docs/API_LAYERS.md lists items that are not public: {extra:?}"
    );
    for (p, layer) in &rows {
        assert_eq!(*layer, layer_of(p), "{p} is in layer {}", layer_of(p));
    }
    // Layer 1 is small on purpose.
    let root: Vec<&String> = found.iter().filter(|p| layer_of(p) == 1).collect();
    assert!(
        root.iter().any(|p| *p == "occur::parse") && root.len() <= 8,
        "{root:?}"
    );
}

/// The lines of a Markdown file before its first link (`](` or an HTML
/// `href=` / `src=`), counting every line from the top.
fn lines_before_first_link(text: &str) -> usize {
    text.lines()
        .position(|l| l.contains("](") || l.contains("href=") || l.contains("src="))
        .unwrap_or(usize::MAX)
}

/// A-PD 2 and 6: the README front door is at most 15 lines before its
/// first link (install, one Layer 1 example, one sentence), and that
/// example is the doc-tested one (src/lib.rs includes README.md).
#[test]
fn readme_front_door_is_short() {
    let r = read("README.md");
    let n = lines_before_first_link(&r);
    assert!(
        n <= 15,
        "README.md has {n} lines before its first link (at most 15)"
    );
    let head: Vec<&str> = r.lines().take(n).collect();
    let head = head.join("\n");
    assert!(head.contains("cargo add occur"), "install line");
    assert!(
        head.contains("```rust") && head.contains("occur::parse("),
        "Layer 1 example"
    );
    assert_eq!(head.matches("```rust").count(), 1, "one example");
    assert!(read("src/lib.rs").contains("#[doc = include_str!(\"../README.md\")]"));
    assert!(lines_before_first_link("a\nb\n[c](d)\n") == 2);
}

// ---- Build step 5: the conformance suite (conformance/v1/) -------------

/// `[[file]]` and `[[source]]` tables of conformance/v1/sources.toml, as
/// key/value maps (the file uses only `key = "string"` and integers).
fn conformance_tables(kind: &str) -> Vec<std::collections::BTreeMap<String, String>> {
    let text = read("conformance/v1/sources.toml");
    let mut out = Vec::new();
    let mut cur: Option<std::collections::BTreeMap<String, String>> = None;
    for line in text.lines().map(str::trim) {
        if line.starts_with("[[") {
            if let Some(t) = cur.take() {
                out.push(t);
            }
            if line == format!("[[{kind}]]") {
                cur = Some(Default::default());
            }
            continue;
        }
        if let (Some(t), Some((k, v))) = (cur.as_mut(), line.split_once(" = ")) {
            t.insert(k.to_string(), v.trim_matches('"').to_string());
        }
    }
    out.extend(cur);
    out
}

/// Spec section 5: every vendored conformance input is MIT, BSD-3-Clause or
/// Apache-2.0 and matches the SHA-256 pinned in sources.toml; MPL-2.0 sets
/// are only fetched into the gitignored cache, never listed as files; every
/// case line names an allowed licence; the suite's own files carry the
/// contributor header.
#[test]
fn conformance_sources_are_pinned_and_permissive() {
    let allowed = ["MIT", "BSD-3-Clause", "Apache-2.0"];
    let ok = |l: &str| l.split(" AND ").all(|p| allowed.contains(&p));
    let toml = read("conformance/v1/sources.toml");
    let corpus = toml
        .lines()
        .find_map(|l| l.strip_prefix("corpus = "))
        .expect("corpus")
        .trim_matches('"')
        .to_string();
    for s in conformance_tables("source") {
        assert!(ok(&s["license"]), "{}: {}", s["name"], s["license"]);
    }
    let files = conformance_tables("file");
    assert!(files.len() > 20, "sources.toml lists {} files", files.len());
    for f in &files {
        let rel = if f["path"].starts_with("conformance/") {
            f["path"].clone()
        } else {
            format!("{corpus}/{}", f["path"])
        };
        let bytes = fs::read(root().join(&rel)).unwrap_or_else(|e| panic!("{rel}: {e}"));
        assert_eq!(
            sha256(&bytes),
            f["sha256"],
            "{rel}: sha256 differs from sources.toml"
        );
    }
    let mpl = conformance_tables("mpl");
    assert_eq!(mpl.len(), 3);
    for m in &mpl {
        assert_eq!(m["license"], "MPL-2.0");
        assert!(
            !files.iter().any(|f| f["source"] == m["name"]),
            "{} must not be vendored",
            m["name"]
        );
        assert!(m["sha256"].len() == 64, "{}: pinned sha256", m["name"]);
    }
    assert!(read(".gitignore").contains("/conformance/v1/.cache/"));
    let cases = root().join("conformance/v1/cases");
    let mut n = 0;
    for e in fs::read_dir(&cases).unwrap() {
        let p = e.unwrap().path();
        for line in fs::read_to_string(&p).unwrap().lines() {
            let l = line
                .split("\"license\": \"")
                .nth(1)
                .and_then(|r| r.split('"').next())
                .unwrap_or_else(|| panic!("{}: a case without a license", p.display()));
            assert!(ok(l), "{}: {l}", p.display());
            n += 1;
        }
    }
    assert!(n > 1600, "{n} cases");
    for f in [
        "conformance/v1/README.md",
        "conformance/v1/sources.toml",
        "conformance/v1/build.py",
        "conformance/v1/runner.py",
        "conformance/v1/fetch_mpl.py",
        "conformance/v1/adapters/occur_cli.py",
    ] {
        let head: String = read(f).lines().take(4).collect::<Vec<_>>().join("\n");
        assert!(
            head.contains("SPDX-License-Identifier: Apache-2.0")
                && head.contains("Copyright (C) 2026 Deep Mehta"),
            "{f}: contributor header"
        );
    }
}

/// The Markdown pages of the documentation: README.md, every file under
/// docs/ except the generated book, and every crate README.
fn doc_pages() -> Vec<String> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        for e in fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                if p.file_name().is_some_and(|n| n != "book") {
                    walk(&p, out);
                }
            } else if p.extension().is_some_and(|x| x == "md") {
                out.push(p);
            }
        }
    }
    let mut paths = Vec::new();
    walk(&root().join("docs"), &mut paths);
    for e in fs::read_dir(root().join("crates")).unwrap() {
        let readme = e.unwrap().path().join("README.md");
        if readme.exists() {
            paths.push(readme);
        }
    }
    paths.push(root().join("README.md"));
    let mut out: Vec<String> = paths
        .iter()
        .map(|p| {
            p.strip_prefix(root())
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/")
        })
        .collect();
    out.sort();
    out
}

/// The fenced code blocks of a Markdown text: (info string, body).
fn fenced_blocks(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut open: Option<(String, String)> = None;
    for line in text.lines() {
        match open.as_mut() {
            None => {
                if let Some(info) = line.strip_prefix("```") {
                    open = Some((info.trim().to_string(), String::new()));
                }
            }
            Some((_, body)) => {
                if line.trim_start() == "```" {
                    out.push(open.take().unwrap());
                } else {
                    body.push_str(line);
                    body.push('\n');
                }
            }
        }
    }
    out
}

/// A source file without its two SPDX header lines.
fn without_header(path: &str) -> String {
    let text = read(path);
    let mut lines = text.split_inclusive('\n');
    let first = lines.next().unwrap_or_default();
    let second = lines.next().unwrap_or_default();
    assert!(
        first.contains("SPDX-License-Identifier") && second.contains("Copyright"),
        "{path} has no SPDX header"
    );
    lines.collect()
}

/// End state, build step 9: every code example of the documentation is
/// compiled or run by a test. Rust blocks are doc-tests (the page is
/// included by `src/lib.rs` or `crates/occur-icu/src/lib.rs`); Python
/// blocks run in crates/occur-py/tests (test_docs.py for docs/,
/// test_readme.py for the READMEs); JavaScript blocks run in
/// crates/occur-wasm/tests (docs.test.mjs, readme.test.mjs); a C block is
/// a C file that scripts/c_smoke.sh compiles and runs, without its licence
/// lines. `console`, `text`, `sh`, `cmake` and `json` blocks are transcripts
/// or commands, not examples. The .ics recipe's block is
/// examples/ics_expand.rs itself (generated), which cargo builds.
#[test]
fn every_doc_example_is_tested() {
    let c_files = [
        "crates/occur-ffi/tests/c/quickstart.c",
        "examples/c/libical_migration.c",
    ];
    let c_sources: Vec<String> = c_files.iter().map(|f| without_header(f)).collect();
    let py_tested = |page: &str| {
        page.starts_with("docs/") || page == "README.md" || page == "crates/occur-py/README.md"
    };
    let js_tested = |page: &str| {
        page.starts_with("docs/") || page == "README.md" || page == "crates/occur-wasm/README.md"
    };
    let mut counted = 0;
    for page in doc_pages() {
        let text = read(&page);
        for (info, body) in fenced_blocks(&text) {
            let lang = info.split(',').next().unwrap_or("").trim();
            match lang {
                "rust" => {
                    assert!(
                        info == "rust",
                        "{page}: a Rust example must run as a doc-test (```{info})"
                    );
                    if page == "docs/ics-recipe.md" {
                        assert!(
                            text.contains("<!-- BEGIN GENERATED: ics-example -->"),
                            "{page}: the example block is generated from examples/ics_expand.rs"
                        );
                    } else if page == "crates/occur-icu/README.md" {
                        assert!(
                            read("crates/occur-icu/src/lib.rs")
                                .contains("include_str!(\"../README.md\")"),
                            "{page}: Rust blocks, but the page is not a doc-test of occur-icu"
                        );
                    } else {
                        assert!(
                            read("src/lib.rs").contains(&format!("include_str!(\"../{page}\")")),
                            "{page}: Rust blocks, but the page is not a doc-test (include it in src/lib.rs)"
                        );
                    }
                }
                "python" => assert!(py_tested(&page), "{page}: no test runs its Python blocks"),
                "js" => assert!(
                    js_tested(&page),
                    "{page}: no test runs its JavaScript blocks"
                ),
                "c" => assert!(
                    c_sources.contains(&body),
                    "{page}: a C block must be one of {c_files:?} without its licence lines"
                ),
                "" | "console" | "text" | "sh" | "cmake" | "json" | "toml" => continue,
                other => panic!("{page}: unexpected code block language {other:?}"),
            }
            counted += 1;
        }
    }
    assert!(counted >= 30, "only {counted} examples found");
}

/// End state, build step 9: the C section of docs/API_LAYERS.md names every
/// function and constant of the generated header (an `OCCUR_X_*` row
/// covers every constant with that prefix).
#[test]
fn every_c_name_is_in_the_layer_table() {
    let layers = read("docs/API_LAYERS.md");
    let c = layers
        .split("## C (`crates/occur-ffi`)")
        .nth(1)
        .expect("API_LAYERS.md has a C section");
    let header = read("crates/occur-ffi/include/occur.h");
    let mut names = Vec::new();
    for line in header.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("#define ") {
            let name = rest.split_whitespace().next().unwrap_or("");
            let name = name.split('(').next().unwrap_or("");
            if name.starts_with("OCCUR_") && name != "OCCUR_H" {
                names.push(name.to_string());
            }
        }
        for (i, _) in line.match_indices("occur_") {
            let tail = &line[i..];
            let end = tail
                .find(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_'))
                .unwrap_or(tail.len());
            if tail[end..].starts_with('(') && (i == 0 || !line[..i].ends_with('_')) {
                names.push(tail[..end].to_string());
            }
        }
    }
    names.sort();
    names.dedup();
    assert!(
        names.len() > 40,
        "only {} names read from occur.h",
        names.len()
    );
    for name in &names {
        let covered = c.contains(&format!("`{name}`"))
            || name
                .match_indices('_')
                .any(|(i, _)| c.contains(&format!("`{}_*`", &name[..i])));
        assert!(
            covered,
            "{name} (occur.h) is not in the C table of docs/API_LAYERS.md"
        );
    }
}
