/* SPDX-License-Identifier: Apache-2.0 */
/* Copyright (C) 2026 Deep Mehta */
/* On macOS the abi3 extension links Python as @rpath/Python3.framework/...,
 * but PyO3 embeds no LC_RPATH. The unit-test executable then aborts at
 * startup with "Library not loaded". Add the interpreter's framework prefix
 * so the framework resolves whichever Python PyO3 selected. */
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-env-changed=PYO3_PYTHON");
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
        return;
    }
    let python = std::env::var("PYO3_PYTHON").unwrap_or_else(|_| "python3".to_string());
    let query = "import sysconfig; print(sysconfig.get_config_var('PYTHONFRAMEWORKPREFIX') or '')";
    match Command::new(&python).args(["-c", query]).output() {
        Ok(out) if out.status.success() => {
            let prefix = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !prefix.is_empty() {
                println!("cargo:rustc-link-arg=-Wl,-rpath,{prefix}");
            }
        }
        Ok(out) => println!(
            "cargo:warning=could not query the Python framework prefix: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ),
        Err(err) => println!("cargo:warning=could not run {python}: {err}"),
    }
}
