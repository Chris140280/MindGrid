# Third-Party-Lizenzen (Abhängigkeits-Lizenzbericht)

Erstellt am 2026-12-23 mit `cargo license --avoid-build-deps --avoid-dev-deps --json` für MindGrid v1.6.0 — App und Installer, alle direkten und transitiven Abhängigkeiten.

**575 Crate-Versionen** in **513 Crates** insgesamt (29 Lizenzgruppen). Die Verteilung ist unten nach Lizenz gruppiert; Mehrfachversionen eines Crates sind in einer Zeile zusammengefasst. Die Spalte „Enthalten in“ ist vereinheitlicht auf „App/Installer“, da der Bericht den vollständigen Abhängigkeitsbaum von App und Installer-Build abdeckt.

Es gibt **keine starken Copyleft-Lizenzen (GPL/AGPL)** im Abhängigkeitsbaum.
LGPL erscheint nur als *Option* in Dual-Lizenzen (z. B. `r-efi`: Apache-2.0 OR LGPL-2.1-or-later OR MIT) — es wird jeweils die permissive Option gewählt (betroffene Crates: `r-efi`). MPL-2.0 (dateiweises Copyleft, uneingeschränkte Nutzung und Weitergabe erlaubt): `MPL-2.0`. `epaint_default_fonts` bündelt Schriften unter OFL-1.1 und Ubuntu-font-1.0. Die eigenen Symbol-SVGs in `assets/symbols/` stehen unter MIT (Projekt-Lizenz).

## (Apache-2.0 OR MIT) AND BSD-3-Clause (1)

| Crate | Version(en) | Enthalten in | Repository |
|---|---|---|---|
| `encoding_rs` | 0.8.44 | App/Installer | https://github.com/hsivonen/encoding_rs |

## (Apache-2.0 OR MIT) AND OFL-1.1 AND Ubuntu-font-1.0 (1)

| Crate | Version(en) | Enthalten in | Repository |
|---|---|---|---|
| `epaint_default_fonts` | 0.31.1 | App/Installer | https://github.com/emilk/egui/tree/master/crates/epaint_default_fonts |

## (Apache-2.0 OR MIT) AND Unicode-3.0 (3)

| Crate | Version(en) | Enthalten in | Repository |
|---|---|---|---|
| `unicode-ident` | 1.0.27 | App/Installer | https://github.com/dtolnay/unicode-ident |
| `unicode-normalization` | 0.1.26 | App/Installer | https://github.com/unicode-rs/unicode-normalization |
| `unicode-properties` | 0.1.5 | App/Installer | https://github.com/unicode-rs/unicode-properties |

## 0BSD OR Apache-2.0 OR MIT (1)

| Crate | Version(en) | Enthalten in | Repository |
|---|---|---|---|
| `adler2` | 2.0.1 | App/Installer | https://github.com/oyvindln/adler2 |

## Apache-2.0 (18)

| Crate | Version(en) | Enthalten in | Repository |
|---|---|---|---|
| `ab_glyph` | 0.2.33 | App/Installer | https://github.com/alexheretic/ab-glyph |
| `ab_glyph_rasterizer` | 0.1.10 | App/Installer | https://github.com/alexheretic/ab-glyph |
| `accesskit_winit` | 0.23.1 | App/Installer | https://github.com/AccessKit/accesskit |
| `alacritty_terminal` | 0.25.1 | App/Installer | https://github.com/alacritty/alacritty |
| `allsorts-azul` | 0.17.4 | App/Installer | https://github.com/fschutt/allsorts-azul |
| `codespan-reporting` | 0.11.1 | App/Installer | https://github.com/brendanzab/codespan |
| `gethostname` | 1.1.0 | App/Installer | https://codeberg.org/swsnr/gethostname.rs.git |
| `glutin` | 0.32.3 | App/Installer | https://github.com/rust-windowing/glutin |
| `glutin_egl_sys` | 0.7.1 | App/Installer | https://github.com/rust-windowing/glutin |
| `glutin_glx_sys` | 0.6.1 | App/Installer | https://github.com/rust-windowing/glutin |
| `glutin_wgl_sys` | 0.6.1 | App/Installer | https://github.com/rust-windowing/glutin |
| `owned_ttf_parser` | 0.25.3 | App/Installer | https://github.com/alexheretic/owned-ttf-parser |
| `spirv` | 0.3.0+sdk-1.3.268.0 | App/Installer | https://github.com/gfx-rs/rspirv |
| `unicode-canonical-combining-class` | 1.0.0 | App/Installer | https://github.com/yeslogic/unicode-canonical-combining-class |
| `unicode-general-category` | 1.1.0 | App/Installer | https://github.com/yeslogic/unicode-general-category |
| `unicode-joining-type` | 1.0.0 | App/Installer | https://github.com/yeslogic/unicode-joining-type |
| `winit` | 0.30.13 | App/Installer | https://github.com/rust-windowing/winit |
| `zopfli` | 0.8.4 | App/Installer | https://github.com/zopfli-rs/zopfli |

## Apache-2.0 AND ISC (1)

| Crate | Version(en) | Enthalten in | Repository |
|---|---|---|---|
| `ring` | 0.17.14 | App/Installer | https://github.com/briansmith/ring |

## Apache-2.0 AND MIT (1)

| Crate | Version(en) | Enthalten in | Repository |
|---|---|---|---|
| `dpi` | 0.1.2 | App/Installer | https://github.com/rust-windowing/winit |

## Apache-2.0 OR Apache-2.0 WITH LLVM-exception OR MIT (6)

| Crate | Version(en) | Enthalten in | Repository |
|---|---|---|---|
| `linux-raw-sys` | 0.4.15, 0.12.1 | App/Installer | https://github.com/sunfishcode/linux-raw-sys |
| `rustix` | 0.38.44, 1.1.6 | App/Installer | https://github.com/bytecodealliance/rustix |
| `rustix-openpty` | 0.2.0 | App/Installer | https://github.com/sunfishcode/rustix-openpty |
| `wasi` | 0.11.1+wasi-snapshot-preview1 | App/Installer | https://github.com/bytecodealliance/wasi |
| `wasip2` | 1.0.4+wasi-0.2.12 | App/Installer | https://github.com/bytecodealliance/wasi-rs |
| `wit-bindgen` | 0.57.1 | App/Installer | https://github.com/bytecodealliance/wit-bindgen |

## Apache-2.0 OR BSD-2-Clause OR MIT (2)

| Crate | Version(en) | Enthalten in | Repository |
|---|---|---|---|
| `zerocopy` | 0.8.66 | App/Installer | https://github.com/google/zerocopy |
| `zerocopy-derive` | 0.8.66 | App/Installer | https://github.com/google/zerocopy |

## Apache-2.0 OR BSD-3-Clause (2)

| Crate | Version(en) | Enthalten in | Repository |
|---|---|---|---|
| `moxcms` | 0.8.2 | App/Installer | https://github.com/awxkee/moxcms.git |
| `pxfm` | 0.2.2 | App/Installer | https://github.com/awxkee/pxfm |

## Apache-2.0 OR BSD-3-Clause OR MIT (2)

| Crate | Version(en) | Enthalten in | Repository |
|---|---|---|---|
| `num_enum` | 0.7.6 | App/Installer | https://github.com/illicitonion/num_enum |
| `num_enum_derive` | 0.7.6 | App/Installer | https://github.com/illicitonion/num_enum |

## Apache-2.0 OR CC0-1.0 OR MIT-0 (1)

| Crate | Version(en) | Enthalten in | Repository |
|---|---|---|---|
| `constant_time_eq` | 0.6.2 | App/Installer | https://codeberg.org/cesarb/constant_time_eq |

## Apache-2.0 OR ISC OR MIT (1)

| Crate | Version(en) | Enthalten in | Repository |
|---|---|---|---|
| `rustls` | 0.23.49 | App/Installer | https://github.com/rustls/rustls |

## Apache-2.0 OR LGPL-2.1-or-later OR MIT (1)

| Crate | Version(en) | Enthalten in | Repository |
|---|---|---|---|
| `r-efi` | 5.3.0, 7.2.0 | App/Installer | https://github.com/r-efi/r-efi |

## Apache-2.0 OR MIT (291)

| Crate | Version(en) | Enthalten in | Repository |
|---|---|---|---|
| `accesskit` | 0.17.1 | App/Installer | https://github.com/AccessKit/accesskit |
| `accesskit_atspi_common` | 0.10.1 | App/Installer | https://github.com/AccessKit/accesskit |
| `accesskit_consumer` | 0.26.0 | App/Installer | https://github.com/AccessKit/accesskit |
| `accesskit_macos` | 0.18.1 | App/Installer | https://github.com/AccessKit/accesskit |
| `accesskit_unix` | 0.13.1 | App/Installer | https://github.com/AccessKit/accesskit |
| `accesskit_windows` | 0.24.1 | App/Installer | https://github.com/AccessKit/accesskit |
| `aes` | 0.9.4 | App/Installer | https://github.com/RustCrypto/block-ciphers |
| `ahash` | 0.8.17 | App/Installer | https://github.com/tkaitchuck/ahash |
| `android-activity` | 0.6.2 | App/Installer | https://github.com/rust-mobile/android-activity |
| `android_system_properties` | 0.1.7 | App/Installer | https://github.com/nical/android_system_properties |
| `anyhow` | 1.0.105 | App/Installer | https://github.com/dtolnay/anyhow |
| `arboard` | 3.7.0 | App/Installer | https://github.com/1Password/arboard |
| `arrayvec` | 0.7.9 | App/Installer | https://github.com/bluss/arrayvec |
| `as-raw-xcb-connection` | 1.0.1 | App/Installer | https://github.com/psychon/as-raw-xcb-connection |
| `ash` | 0.38.0+1.3.281 | App/Installer | https://github.com/ash-rs/ash |
| `async-broadcast` | 0.7.2 | App/Installer | https://github.com/smol-rs/async-broadcast |
| `async-channel` | 2.5.0 | App/Installer | https://github.com/smol-rs/async-channel |
| `async-executor` | 1.14.1 | App/Installer | https://github.com/smol-rs/async-executor |
| `async-fs` | 2.3.0 | App/Installer | https://github.com/smol-rs/async-fs |
| `async-io` | 2.6.0 | App/Installer | https://github.com/smol-rs/async-io |
| `async-lock` | 3.5.0 | App/Installer | https://github.com/smol-rs/async-lock |
| `async-net` | 2.0.0 | App/Installer | https://github.com/smol-rs/async-net |
| `async-process` | 2.6.0 | App/Installer | https://github.com/smol-rs/async-process |
| `async-recursion` | 1.2.0 | App/Installer | https://github.com/dcchut/async-recursion |
| `async-signal` | 0.2.15 | App/Installer | https://github.com/smol-rs/async-signal |
| `async-task` | 4.8.0 | App/Installer | https://github.com/smol-rs/async-task |
| `async-trait` | 0.1.92 | App/Installer | https://github.com/dtolnay/async-trait |
| `atomic-waker` | 1.1.2 | App/Installer | https://github.com/smol-rs/atomic-waker |
| `atspi` | 0.22.0 | App/Installer | https://github.com/odilia-app/atspi |
| `atspi-common` | 0.6.0 | App/Installer | https://github.com/odilia-app/atspi |
| `atspi-connection` | 0.6.0 | App/Installer | https://github.com/odilia-app/atspi/ |
| `atspi-proxies` | 0.6.0 | App/Installer | https://github.com/odilia-app/atspi |
| `base64` | 0.22.1, 0.23.1 | App/Installer | https://github.com/marshallpierce/rust-base64 |
| `bit-set` | 0.8.0 | App/Installer | https://github.com/contain-rs/bit-set |
| `bit-vec` | 0.8.0 | App/Installer | https://github.com/contain-rs/bit-vec |
| `bitflags` | 1.3.2, 2.13.2 | App/Installer | https://github.com/bitflags/bitflags |
| `block-buffer` | 0.10.4, 0.12.3 | App/Installer | https://github.com/RustCrypto/utils |
| `block-padding` | 0.4.2 | App/Installer | https://github.com/RustCrypto/utils |
| `blocking` | 1.7.0 | App/Installer | https://github.com/smol-rs/blocking |
| `bumpalo` | 3.20.4 | App/Installer | https://github.com/fitzgen/bumpalo |
| `cbc` | 0.2.1 | App/Installer | https://github.com/RustCrypto/block-modes |
| `cfg-if` | 1.0.5 | App/Installer | https://github.com/rust-lang/cfg-if |
| `cgl` | 0.3.2 | App/Installer | https://github.com/servo/cgl-rs |
| `chrono` | 0.4.46 | App/Installer | https://github.com/chronotope/chrono |
| `cipher` | 0.5.3 | App/Installer | https://github.com/RustCrypto/traits |
| `concurrent-queue` | 2.5.0 | App/Installer | https://github.com/smol-rs/concurrent-queue |
| `const-oid` | 0.10.3 | App/Installer | https://github.com/RustCrypto/formats |
| `core-foundation` | 0.9.4 | App/Installer | https://github.com/servo/core-foundation-rs |
| `core-foundation-sys` | 0.8.7 | App/Installer | https://github.com/servo/core-foundation-rs |
| `core-graphics` | 0.23.2 | App/Installer | https://github.com/servo/core-foundation-rs |
| `core-graphics-types` | 0.1.3 | App/Installer | https://github.com/servo/core-foundation-rs |
| `core_detect` | 1.0.0 | App/Installer | https://github.com/thomcc/core_detect |
| `cpubits` | 0.1.1 | App/Installer | https://github.com/RustCrypto/utils |
| `cpufeatures` | 0.2.17, 0.3.2 | App/Installer | https://github.com/RustCrypto/utils |
| `crc32fast` | 1.5.6 | App/Installer | https://github.com/srijs/rust-crc32fast |
| `crossbeam-channel` | 0.5.17 | App/Installer | https://github.com/crossbeam-rs/crossbeam |
| `crossbeam-utils` | 0.8.23 | App/Installer | https://github.com/crossbeam-rs/crossbeam |
| `crypto-common` | 0.1.7, 0.2.2 | App/Installer | https://github.com/RustCrypto/traits |
| `data-url` | 0.3.2 | App/Installer | https://github.com/servo/rust-url |
| `deranged` | 0.5.9 | App/Installer | https://github.com/jhpratt/deranged |
| `digest` | 0.10.7, 0.11.3 | App/Installer | https://github.com/RustCrypto/traits |
| `directories` | 6.0.0 | App/Installer | https://github.com/soc/directories-rs |
| `dirs-sys` | 0.5.0 | App/Installer | https://github.com/dirs-dev/dirs-sys-rs |
| `displaydoc` | 0.2.7 | App/Installer | https://github.com/yaahc/displaydoc |
| `document-features` | 0.2.12 | App/Installer | https://github.com/slint-ui/document-features |
| `downcast-rs` | 1.2.1 | App/Installer | https://github.com/marcianx/downcast-rs |
| `ecb` | 0.2.1 | App/Installer | https://github.com/RustCrypto/block-modes |
| `ecolor` | 0.31.1 | App/Installer | https://github.com/emilk/egui |
| `eframe` | 0.31.1 | App/Installer | https://github.com/emilk/egui/tree/master/crates/eframe |
| `egui` | 0.31.1 | App/Installer | https://github.com/emilk/egui |
| `egui-wgpu` | 0.31.1 | App/Installer | https://github.com/emilk/egui/tree/master/crates/egui-wgpu |
| `egui-winit` | 0.31.1 | App/Installer | https://github.com/emilk/egui/tree/master/crates/egui-winit |
| `egui_glow` | 0.31.1 | App/Installer | https://github.com/emilk/egui/tree/master/crates/egui_glow |
| `emath` | 0.31.1 | App/Installer | https://github.com/emilk/egui/tree/master/crates/emath |
| `enumflags2` | 0.7.12 | App/Installer | https://github.com/meithecatte/enumflags2 |
| `enumflags2_derive` | 0.7.12 | App/Installer | https://github.com/meithecatte/enumflags2 |
| `epaint` | 0.31.1 | App/Installer | https://github.com/emilk/egui/tree/master/crates/epaint |
| `equivalent` | 1.0.3 | App/Installer | https://github.com/indexmap-rs/equivalent |
| `errno` | 0.3.15 | App/Installer | https://github.com/lambda-fairy/rust-errno |
| `euclid` | 0.22.14 | App/Installer | https://github.com/servo/euclid |
| `event-listener` | 5.4.2 | App/Installer | https://github.com/smol-rs/event-listener |
| `event-listener-strategy` | 0.5.4 | App/Installer | https://github.com/smol-rs/event-listener-strategy |
| `fallible-iterator` | 0.3.0 | App/Installer | https://github.com/sfackler/rust-fallible-iterator |
| `fallible-streaming-iterator` | 0.1.9 | App/Installer | https://github.com/sfackler/fallible-streaming-iterator |
| `fastrand` | 2.5.0 | App/Installer | https://github.com/smol-rs/fastrand |
| `fdeflate` | 0.3.7 | App/Installer | https://github.com/image-rs/fdeflate |
| `flate2` | 1.1.11 | App/Installer | https://github.com/rust-lang/flate2-rs |
| `foreign-types` | 0.5.0 | App/Installer | https://github.com/sfackler/foreign-types |
| `foreign-types-macros` | 0.2.4 | App/Installer | https://github.com/sfackler/foreign-types |
| `foreign-types-shared` | 0.3.1 | App/Installer | https://github.com/sfackler/foreign-types |
| `form_urlencoded` | 1.2.3 | App/Installer | https://github.com/servo/rust-url |
| `futures-channel` | 0.3.34 | App/Installer | https://github.com/rust-lang/futures-rs |
| `futures-core` | 0.3.34 | App/Installer | https://github.com/rust-lang/futures-rs |
| `futures-io` | 0.3.34 | App/Installer | https://github.com/rust-lang/futures-rs |
| `futures-lite` | 2.7.0 | App/Installer | https://github.com/smol-rs/futures-lite |
| `futures-macro` | 0.3.34 | App/Installer | https://github.com/rust-lang/futures-rs |
| `futures-sink` | 0.3.34 | App/Installer | https://github.com/rust-lang/futures-rs |
| `futures-task` | 0.3.34 | App/Installer | https://github.com/rust-lang/futures-rs |
| `futures-util` | 0.3.34 | App/Installer | https://github.com/rust-lang/futures-rs |
| `getrandom` | 0.2.17, 0.3.4, 0.4.4 | App/Installer | https://github.com/rust-random/getrandom |
| `gif` | 0.13.3, 0.14.2 | App/Installer | https://github.com/image-rs/image-gif |
| `gl-context-loader` | 0.1.10 | App/Installer | https://github.com/fschutt/gl-context-loader |
| `global-hotkey` | 0.11.0 | App/Installer | https://github.com/tauri-apps/global-hotkey |
| `gpu-alloc` | 0.6.2 | App/Installer | https://github.com/zakarumych/gpu-alloc |
| `gpu-alloc-types` | 0.3.1 | App/Installer | https://github.com/zakarumych/gpu-alloc |
| `gpu-descriptor` | 0.3.2 | App/Installer | https://github.com/zakarumych/gpu-descriptor |
| `gpu-descriptor-types` | 0.2.0 | App/Installer | https://github.com/zakarumych/gpu-descriptor |
| `half` | 2.7.1 | App/Installer | https://github.com/VoidStarKat/half-rs |
| `hashbrown` | 0.14.5, 0.15.5, 0.17.2 | App/Installer | https://github.com/rust-lang/hashbrown |
| `hashlink` | 0.9.1 | App/Installer | https://github.com/kyren/hashlink |
| `heck` | 0.4.1, 0.5.0 | App/Installer | https://github.com/withoutboats/heck |
| `hermit-abi` | 0.5.3 | App/Installer | https://github.com/hermit-os/hermit-rs |
| `hex` | 0.4.3 | App/Installer | https://github.com/KokaKiwi/rust-hex |
| `home` | 0.5.12 | App/Installer | https://github.com/rust-lang/cargo |
| `hybrid-array` | 0.4.16 | App/Installer | https://github.com/RustCrypto/hybrid-array |
| `hyphenation` | 0.8.4 | App/Installer | https://github.com/tapeinosyne/hyphenation |
| `hyphenation_commons` | 0.8.4 | App/Installer | https://github.com/tapeinosyne/hyphenation |
| `iana-time-zone` | 0.1.65 | App/Installer | https://github.com/strawlab/iana-time-zone |
| `iana-time-zone-haiku` | 0.1.2 | App/Installer | https://github.com/strawlab/iana-time-zone |
| `idna` | 1.1.0 | App/Installer | https://github.com/servo/rust-url/ |
| `idna_adapter` | 1.2.2 | App/Installer | https://github.com/hsivonen/idna_adapter |
| `image` | 0.25.10 | App/Installer | https://github.com/image-rs/image |
| `image-webp` | 0.2.5 | App/Installer | https://github.com/image-rs/image-webp |
| `immutable-chunkmap` | 2.1.8 | App/Installer | https://github.com/estokes/immutable-chunkmap |
| `indexmap` | 2.15.0 | App/Installer | https://github.com/indexmap-rs/indexmap |
| `inout` | 0.2.6 | App/Installer | https://github.com/RustCrypto/utils |
| `itoa` | 1.0.19 | App/Installer | https://github.com/dtolnay/itoa |
| `jni` | 0.22.5 | App/Installer | https://github.com/jni-rs/jni-rs |
| `jni-macros` | 0.22.5 | App/Installer | https://github.com/jni-rs/jni-rs |
| `jni-sys` | 0.3.1, 0.4.1 | App/Installer | https://github.com/jni-rs/jni-sys |
| `jni-sys-macros` | 0.4.1 | App/Installer | https://github.com/jni-rs/jni-sys |
| `js-sys` | 0.3.107 | App/Installer | https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/js-sys |
| `keyboard-types` | 0.8.3 | App/Installer | https://github.com/rust-windowing/keyboard-types |
| `khronos-egl` | 6.0.0 | App/Installer | https://github.com/timothee-haudebourg/khronos-egl |
| `kurbo` | 0.11.3 | App/Installer | https://github.com/linebender/kurbo |
| `lazy_static` | 1.5.1 | App/Installer | https://github.com/rust-lang-nursery/lazy-static.rs |
| `libc` | 0.2.191 | App/Installer | https://github.com/rust-lang/libc |
| `litrs` | 1.1.0 | App/Installer | https://github.com/LukasKalbertodt/litrs |
| `lock_api` | 0.4.14 | App/Installer | https://github.com/Amanieu/parking_lot |
| `log` | 0.4.35 | App/Installer | https://github.com/rust-lang/log |
| `md-5` | 0.11.0 | App/Installer | https://github.com/RustCrypto/hashes |
| `memmap2` | 0.9.12 | App/Installer | https://github.com/RazrFalcon/memmap2-rs |
| `metal` | 0.31.0 | App/Installer | https://github.com/gfx-rs/metal-rs |
| `miow` | 0.6.1 | App/Installer | https://github.com/yoshuawuyts/miow |
| `mmapio` | 0.9.1 | App/Installer | https://github.com/henrylee2cn/mmapio |
| `multiversion_no_op` | 1.0.0 | App/Installer | https://github.com/hsivonen/multiversion_no_op |
| `naga` | 24.0.0 | App/Installer | https://github.com/gfx-rs/wgpu/tree/trunk/naga |
| `ndk` | 0.9.0 | App/Installer | https://github.com/rust-mobile/ndk |
| `ndk-context` | 0.1.1 | App/Installer | https://github.com/rust-windowing/android-ndk-rs |
| `ndk-sys` | 0.5.0+25.2.9519653, 0.6.0+11769913 | App/Installer | https://github.com/rust-mobile/ndk |
| `nohash-hasher` | 0.2.0 | App/Installer | https://github.com/paritytech/nohash-hasher |
| `num-conv` | 0.2.2 | App/Installer | https://github.com/jhpratt/num-conv |
| `num-traits` | 0.2.19 | App/Installer | https://github.com/rust-num/num-traits |
| `once_cell` | 1.21.4 | App/Installer | https://github.com/matklad/once_cell |
| `ordered-stream` | 0.2.0 | App/Installer | https://github.com/danieldg/ordered-stream |
| `ouroboros` | 0.18.5 | App/Installer | https://github.com/someguynamedjosh/ouroboros |
| `ouroboros_macro` | 0.18.5 | App/Installer | https://github.com/someguynamedjosh/ouroboros |
| `parking` | 2.2.1 | App/Installer | https://github.com/smol-rs/parking |
| `parking_lot` | 0.12.5 | App/Installer | https://github.com/Amanieu/parking_lot |
| `parking_lot_core` | 0.9.12 | App/Installer | https://github.com/Amanieu/parking_lot |
| `paste` | 1.0.15 | App/Installer | https://github.com/dtolnay/paste |
| `pathfinder_geometry` | 0.5.1 | App/Installer | https://github.com/servo/pathfinder |
| `pathfinder_simd` | 0.5.7 | App/Installer | https://github.com/servo/pathfinder |
| `percent-encoding` | 2.3.2 | App/Installer | https://github.com/servo/rust-url/ |
| `pin-project` | 1.2.0 | App/Installer | https://github.com/taiki-e/pin-project |
| `pin-project-internal` | 1.2.0 | App/Installer | https://github.com/taiki-e/pin-project |
| `pin-project-lite` | 0.2.19 | App/Installer | https://github.com/taiki-e/pin-project-lite |
| `pin-utils` | 0.1.1 | App/Installer | https://github.com/rust-lang/pin-utils |
| `piper` | 0.2.5 | App/Installer | https://github.com/smol-rs/piper |
| `plain` | 0.2.3 | App/Installer | https://github.com/randomites/plain |
| `png` | 0.17.16, 0.18.1 | App/Installer | https://github.com/image-rs/image-png |
| `polling` | 3.12.0 | App/Installer | https://github.com/smol-rs/polling |
| `pollster` | 0.4.0 | App/Installer | https://github.com/zesterer/pollster |
| `powerfmt` | 0.2.1 | App/Installer | https://github.com/jhpratt/powerfmt |
| `ppv-lite86` | 0.2.21 | App/Installer | https://github.com/cryptocorrosion/cryptocorrosion |
| `proc-macro-crate` | 3.5.0 | App/Installer | https://github.com/bkchr/proc-macro-crate |
| `proc-macro2` | 1.0.107 | App/Installer | https://github.com/dtolnay/proc-macro2 |
| `proc-macro2-diagnostics` | 0.10.1 | App/Installer | https://github.com/SergioBenitez/proc-macro2-diagnostics |
| `profiling` | 1.0.18 | App/Installer | https://github.com/aclysma/profiling |
| `quick-error` | 2.0.1 | App/Installer | http://github.com/tailhook/quick-error |
| `quote` | 1.0.47 | App/Installer | https://github.com/dtolnay/quote |
| `rand` | 0.8.8, 0.9.5 | App/Installer | https://github.com/rust-random/rand |
| `rand_chacha` | 0.3.1, 0.9.0 | App/Installer | https://github.com/rust-random/rand |
| `rand_core` | 0.6.4, 0.9.5 | App/Installer | https://github.com/rust-random/rand |
| `rangemap` | 1.10.0 | App/Installer | https://github.com/jeffparsons/rangemap |
| `regex-automata` | 0.4.19 | App/Installer | https://github.com/rust-lang/regex |
| `regex-lite` | 0.1.9 | App/Installer | https://github.com/rust-lang/regex |
| `regex-syntax` | 0.8.12 | App/Installer | https://github.com/rust-lang/regex |
| `renderdoc-sys` | 1.1.0 | App/Installer | https://github.com/ebkalderon/renderdoc-rs |
| `resvg` | 0.45.1 | App/Installer | https://github.com/linebender/resvg |
| `roxmltree` | 0.20.0, 0.21.3 | App/Installer | https://github.com/RazrFalcon/roxmltree |
| `rustc-hash` | 1.1.0, 2.1.5 | App/Installer | https://github.com/rust-lang-nursery/rustc-hash |
| `rustls-pki-types` | 1.16.0 | App/Installer | https://github.com/rustls/pki-types |
| `rustversion` | 1.0.23 | App/Installer | https://github.com/dtolnay/rustversion |
| `scoped-tls` | 1.0.1 | App/Installer | https://github.com/alexcrichton/scoped-tls |
| `scopeguard` | 1.2.0 | App/Installer | https://github.com/bluss/scopeguard |
| `serde` | 1.0.230 | App/Installer | https://github.com/serde-rs/serde |
| `serde_core` | 1.0.230 | App/Installer | https://github.com/serde-rs/serde |
| `serde_derive` | 1.0.230 | App/Installer | https://github.com/serde-rs/serde |
| `serde_json` | 1.0.157 | App/Installer | https://github.com/serde-rs/json |
| `serde_repr` | 0.1.21 | App/Installer | https://github.com/dtolnay/serde-repr |
| `sha1` | 0.10.7 | App/Installer | https://github.com/RustCrypto/hashes |
| `sha2` | 0.10.9, 0.11.3 | App/Installer | https://github.com/RustCrypto/hashes |
| `shared_library` | 0.1.9 | App/Installer | https://github.com/tomaka/shared_library/ |
| `shell-words` | 1.1.1 | App/Installer | https://github.com/tmiasko/shell-words |
| `signal-hook` | 0.3.18 | App/Installer | https://github.com/vorner/signal-hook |
| `signal-hook-registry` | 1.4.9 | App/Installer | https://github.com/vorner/signal-hook |
| `simd_cesu8` | 1.2.1 | App/Installer | https://github.com/seancroach/simd_cesu8 |
| `simdutf8` | 0.1.5 | App/Installer | https://github.com/rusticstuff/simdutf8 |
| `simplecss` | 0.2.2 | App/Installer | https://github.com/linebender/simplecss |
| `siphasher` | 1.0.5 | App/Installer | https://github.com/jedisct1/rust-siphash |
| `smallvec` | 1.16.6 | App/Installer | https://github.com/smallvec/smallvec |
| `smol_str` | 0.2.2 | App/Installer | https://github.com/rust-analyzer/smol_str |
| `stable_deref_trait` | 1.2.1 | App/Installer | https://github.com/storyyeller/stable_deref_trait |
| `static_assertions` | 1.1.0 | App/Installer | https://github.com/nvzqz/static-assertions-rs |
| `stringprep` | 0.1.5 | App/Installer | https://github.com/sfackler/rust-stringprep |
| `svgtypes` | 0.15.3 | App/Installer | https://github.com/linebender/svgtypes |
| `syn` | 2.0.119, 3.0.10 | App/Installer | https://github.com/dtolnay/syn |
| `tauri-winrt-notification` | 0.8.1 | App/Installer | https://github.com/tauri-apps/winrt-notification |
| `tempfile` | 3.27.0 | App/Installer | https://github.com/Stebalien/tempfile |
| `thiserror` | 1.0.69, 2.0.21 | App/Installer | https://github.com/dtolnay/thiserror |
| `thiserror-impl` | 1.0.69, 2.0.21 | App/Installer | https://github.com/dtolnay/thiserror |
| `time` | 0.3.55 | App/Installer | https://github.com/time-rs/time |
| `time-core` | 0.1.9 | App/Installer | https://github.com/time-rs/time |
| `toml_datetime` | 1.1.3+spec-1.1.0 | App/Installer | https://github.com/toml-rs/toml |
| `toml_edit` | 0.25.22+spec-1.1.0 | App/Installer | https://github.com/toml-rs/toml |
| `toml_parser` | 1.1.7+spec-1.1.0 | App/Installer | https://github.com/toml-rs/toml |
| `ttf-parser` | 0.25.1 | App/Installer | https://github.com/harfbuzz/ttf-parser |
| `type-map` | 0.5.1 | App/Installer | https://github.com/kardeiz/type-map |
| `typed-path` | 0.13.0 | App/Installer | https://github.com/chipsenkbeil/typed-path |
| `typenum` | 1.20.1 | App/Installer | https://github.com/paholg/typenum |
| `ucd-trie` | 0.1.8 | App/Installer | https://github.com/BurntSushi/ucd-generate |
| `unicode-bidi` | 0.3.18 | App/Installer | https://github.com/servo/unicode-bidi |
| `unicode-bidi-mirroring` | 0.4.0 | App/Installer | https://github.com/RazrFalcon/unicode-bidi-mirroring |
| `unicode-ccc` | 0.4.0 | App/Installer | https://github.com/RazrFalcon/unicode-ccc |
| `unicode-script` | 0.5.9 | App/Installer | https://github.com/unicode-rs/unicode-script |
| `unicode-segmentation` | 1.14.0 | App/Installer | https://github.com/unicode-rs/unicode-segmentation |
| `unicode-vo` | 0.1.0 | App/Installer | https://github.com/RazrFalcon/unicode-vo |
| `unicode-width` | 0.1.14, 0.2.3 | App/Installer | https://github.com/unicode-rs/unicode-width |
| `unicode-xid` | 0.2.6 | App/Installer | https://github.com/unicode-rs/unicode-xid |
| `ureq` | 2.12.1 | App/Installer | https://github.com/algesten/ureq |
| `url` | 2.5.9 | App/Installer | https://github.com/servo/rust-url |
| `usvg` | 0.45.1 | App/Installer | https://github.com/linebender/resvg |
| `utf8_iter` | 1.1.0 | App/Installer | https://github.com/hsivonen/utf8_iter |
| `utf_types` | 1.0.0 | App/Installer | https://github.com/hsivonen/utf_types |
| `uuid` | 1.29.3 | App/Installer | https://github.com/uuid-rs/uuid |
| `vte` | 0.15.0 | App/Installer | https://github.com/alacritty/vte |
| `wasm-bindgen` | 0.2.130 | App/Installer | https://github.com/wasm-bindgen/wasm-bindgen |
| `wasm-bindgen-futures` | 0.4.80 | App/Installer | https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/futures |
| `wasm-bindgen-macro` | 0.2.130 | App/Installer | https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/macro |
| `wasm-bindgen-macro-support` | 0.2.130 | App/Installer | https://github.com/wasm-bindgen/wasm-bindgen/tree/main/crates/macro-support |
| `wasm-bindgen-shared` | 0.2.130 | App/Installer | https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/shared |
| `web-sys` | 0.3.107 | App/Installer | https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/web-sys |
| `web-time` | 1.1.0 | App/Installer | https://github.com/daxpedda/web-time |
| `webbrowser` | 1.2.8 | App/Installer | https://github.com/amodm/webbrowser-rs |
| `weezl` | 0.1.12, 0.2.1 | App/Installer | https://github.com/image-rs/weezl |
| `wgpu` | 24.0.5 | App/Installer | https://github.com/gfx-rs/wgpu |
| `wgpu-core` | 24.0.5 | App/Installer | https://github.com/gfx-rs/wgpu |
| `wgpu-hal` | 24.0.4 | App/Installer | https://github.com/gfx-rs/wgpu |
| `wgpu-types` | 24.0.0 | App/Installer | https://github.com/gfx-rs/wgpu |
| `winapi` | 0.3.9 | App/Installer | https://github.com/retep998/winapi-rs |
| `winapi-i686-pc-windows-gnu` | 0.4.0 | App/Installer | https://github.com/retep998/winapi-rs |
| `winapi-x86_64-pc-windows-gnu` | 0.4.0 | App/Installer | https://github.com/retep998/winapi-rs |
| `windows` | 0.58.0, 0.62.2 | App/Installer | https://github.com/microsoft/windows-rs |
| `windows-collections` | 0.3.2 | App/Installer | https://github.com/microsoft/windows-rs |
| `windows-core` | 0.58.0, 0.62.2 | App/Installer | https://github.com/microsoft/windows-rs |
| `windows-future` | 0.3.2 | App/Installer | https://github.com/microsoft/windows-rs |
| `windows-implement` | 0.58.0, 0.60.2 | App/Installer | https://github.com/microsoft/windows-rs |
| `windows-interface` | 0.58.0, 0.59.3 | App/Installer | https://github.com/microsoft/windows-rs |
| `windows-link` | 0.2.1, 0.100.0, 0.101.0 | App/Installer | https://github.com/microsoft/windows-rs |
| `windows-numerics` | 0.3.1 | App/Installer | https://github.com/microsoft/windows-rs |
| `windows-result` | 0.2.0, 0.4.1 | App/Installer | https://github.com/microsoft/windows-rs |
| `windows-strings` | 0.1.0, 0.5.1 | App/Installer | https://github.com/microsoft/windows-rs |
| `windows-sys` | 0.52.0, 0.59.0, 0.61.2, 0.101.0 | App/Installer | https://github.com/microsoft/windows-rs |
| `windows-targets` | 0.52.6 | App/Installer | https://github.com/microsoft/windows-rs |
| `windows-threading` | 0.2.1 | App/Installer | https://github.com/microsoft/windows-rs |
| `windows-version` | 0.1.7 | App/Installer | https://github.com/microsoft/windows-rs |
| `windows_aarch64_gnullvm` | 0.52.6 | App/Installer | https://github.com/microsoft/windows-rs |
| `windows_aarch64_msvc` | 0.52.6 | App/Installer | https://github.com/microsoft/windows-rs |
| `windows_i686_gnu` | 0.52.6 | App/Installer | https://github.com/microsoft/windows-rs |
| `windows_i686_gnullvm` | 0.52.6 | App/Installer | https://github.com/microsoft/windows-rs |
| `windows_i686_msvc` | 0.52.6 | App/Installer | https://github.com/microsoft/windows-rs |
| `windows_x86_64_gnu` | 0.52.6 | App/Installer | https://github.com/microsoft/windows-rs |
| `windows_x86_64_gnullvm` | 0.52.6 | App/Installer | https://github.com/microsoft/windows-rs |
| `windows_x86_64_msvc` | 0.52.6 | App/Installer | https://github.com/microsoft/windows-rs |
| `x11rb` | 0.13.2 | App/Installer | https://github.com/psychon/x11rb |
| `x11rb-protocol` | 0.13.2 | App/Installer | https://github.com/psychon/x11rb |
| `xmlparser` | 0.13.6 | App/Installer | https://github.com/RazrFalcon/xmlparser |
| `yansi` | 1.0.1 | App/Installer | https://github.com/SergioBenitez/yansi |
| `zeroize` | 1.9.2 | App/Installer | https://github.com/RustCrypto/utils |
| `zeroize_derive` | 1.5.0 | App/Installer | https://github.com/RustCrypto/utils |

## Apache-2.0 OR MIT OR Zlib (15)

| Crate | Version(en) | Enthalten in | Repository |
|---|---|---|---|
| `bytemuck` | 1.25.2 | App/Installer | https://github.com/Lokathor/bytemuck |
| `bytemuck_derive` | 1.12.1 | App/Installer | https://github.com/Lokathor/bytemuck |
| `cursor-icon` | 1.2.0 | App/Installer | https://github.com/rust-windowing/cursor-icon |
| `dispatch2` | 0.3.1 | App/Installer | https://github.com/madsmtm/objc2 |
| `glow` | 0.16.0 | App/Installer | https://github.com/grovesNL/glow |
| `miniz_oxide` | 0.8.9, 0.9.1 | App/Installer | https://github.com/Frommi/miniz_oxide/tree/master/miniz_oxide |
| `objc2-app-kit` | 0.3.2 | App/Installer | https://github.com/madsmtm/objc2 |
| `objc2-core-foundation` | 0.3.2 | App/Installer | https://github.com/madsmtm/objc2 |
| `objc2-core-graphics` | 0.3.2 | App/Installer | https://github.com/madsmtm/objc2 |
| `objc2-io-surface` | 0.3.2 | App/Installer | https://github.com/madsmtm/objc2 |
| `raw-window-handle` | 0.6.2 | App/Installer | https://github.com/rust-windowing/raw-window-handle |
| `tinyvec` | 1.13.3 | App/Installer | https://github.com/Lokathor/tinyvec |
| `xkeysym` | 0.2.1 | App/Installer | https://github.com/notgull/xkeysym |
| `zune-core` | 0.4.12, 0.5.5 | App/Installer | https://github.com/etemesi254/zune-image |
| `zune-jpeg` | 0.4.21, 0.5.17 | App/Installer | https://github.com/etemesi254/zune-image/tree/dev/crates/zune-jpeg |

## BSD-2-Clause (1)

| Crate | Version(en) | Enthalten in | Repository |
|---|---|---|---|
| `arrayref` | 0.3.9 | App/Installer | https://github.com/droundy/arrayref |

## BSD-3-Clause (6)

| Crate | Version(en) | Enthalten in | Repository |
|---|---|---|---|
| `alloc-no-stdlib` | 2.0.4 | App/Installer | https://github.com/dropbox/rust-alloc-no-stdlib |
| `alloc-stdlib` | 0.2.4 | App/Installer | https://github.com/dropbox/rust-alloc-no-stdlib |
| `glyph-names` | 0.2.0 | App/Installer | https://github.com/yeslogic/glyph-names |
| `subtle` | 2.6.1 | App/Installer | https://github.com/dalek-cryptography/subtle |
| `tiny-skia` | 0.11.4 | App/Installer | https://github.com/RazrFalcon/tiny-skia |
| `tiny-skia-path` | 0.11.4 | App/Installer | https://github.com/RazrFalcon/tiny-skia/tree/master/path |

## BSD-3-Clause AND MIT (1)

| Crate | Version(en) | Enthalten in | Repository |
|---|---|---|---|
| `printpdf` | 0.14.0 | App/Installer | https://github.com/fschutt/printpdf |

## BSD-3-Clause OR MIT (1)

| Crate | Version(en) | Enthalten in | Repository |
|---|---|---|---|
| `brotli-decompressor` | 5.0.3 | App/Installer | https://github.com/dropbox/rust-brotli-decompressor |

## BSL-1.0 (2)

| Crate | Version(en) | Enthalten in | Repository |
|---|---|---|---|
| `clipboard-win` | 5.5.0 | App/Installer | https://github.com/DoumanAsh/clipboard-win |
| `error-code` | 3.4.0 | App/Installer | https://github.com/DoumanAsh/error-code |

## CC0-1.0 (1)

| Crate | Version(en) | Enthalten in | Repository |
|---|---|---|---|
| `hexf-parse` | 0.2.1 | App/Installer | https://github.com/lifthrasiir/hexf |

## CDLA-Permissive-2.0 (1)

| Crate | Version(en) | Enthalten in | Repository |
|---|---|---|---|
| `webpki-roots` | 0.26.11, 1.0.12 | App/Installer | https://github.com/rustls/webpki-roots |

## ISC (3)

| Crate | Version(en) | Enthalten in | Repository |
|---|---|---|---|
| `libloading` | 0.8.9 | App/Installer | https://github.com/nagisa/rust_libloading/ |
| `rustls-webpki` | 0.103.17 | App/Installer | https://github.com/rustls/webpki |
| `untrusted` | 0.9.0 | App/Installer | https://github.com/briansmith/untrusted |

## MIT (121)

| Crate | Version(en) | Enthalten in | Repository |
|---|---|---|---|
| `aliasable` | 0.1.3 | App/Installer | https://github.com/avitex/rust-aliasable |
| `ashpd` | 0.11.1 | App/Installer | https://github.com/bilelmoussaoui/ashpd |
| `azul-core` | 0.0.24 | App/Installer | https://github.com/maps4print/azul |
| `azul-css` | 0.0.24 | App/Installer | https://github.com/maps4print/azul |
| `azul-layout` | 0.0.24 | App/Installer | https://github.com/maps4print/azul |
| `bincode` | 1.3.3 | App/Installer | https://github.com/servo/bincode |
| `block` | 0.1.6 | App/Installer | http://github.com/SSheldon/rust-block |
| `block2` | 0.5.1, 0.6.2 | App/Installer | https://github.com/madsmtm/objc2 |
| `calloop` | 0.13.0, 0.14.5 | App/Installer | https://github.com/Smithay/calloop |
| `calloop-wayland-source` | 0.3.0, 0.4.2 | App/Installer | https://github.com/smithay/calloop-wayland-source |
| `color_quant` | 1.1.0 | App/Installer | https://github.com/image-rs/color_quant.git |
| `core_maths` | 0.1.1 | App/Installer | https://github.com/robertbastian/core_maths |
| `crunchy` | 0.2.4 | App/Installer | https://github.com/eira-fransham/crunchy |
| `dispatch` | 0.2.0 | App/Installer | http://github.com/SSheldon/rust-dispatch |
| `dlib` | 0.5.3 | App/Installer | https://github.com/elinorbgr/dlib |
| `endi` | 1.1.1 | App/Installer | https://github.com/zeenix/endi |
| `fax` | 0.2.7 | App/Installer | https://github.com/pdf-rs/fax |
| `filedescriptor` | 0.8.3 | App/Installer | https://github.com/wezterm/wezterm |
| `float-cmp` | 0.9.0 | App/Installer | https://github.com/mikedilger/float-cmp |
| `fontconfig-parser` | 0.5.9 | App/Installer | https://github.com/Riey/fontconfig-parser |
| `fontdb` | 0.23.0 | App/Installer | https://github.com/RazrFalcon/fontdb |
| `generic-array` | 0.14.7 | App/Installer | https://github.com/fizyk20/generic-array.git |
| `glutin-winit` | 0.5.0 | App/Installer | https://github.com/rust-windowing/glutin |
| `grid` | 1.0.1 | App/Installer | https://github.com/becheran/grid |
| `imagesize` | 0.13.0 | App/Installer | https://github.com/Roughsketch/imagesize |
| `ioctl-rs` | 0.1.6 | App/Installer | https://github.com/dcuddeback/ioctl-rs |
| `is-docker` | 0.2.0 | App/Installer | https://github.com/TheLarkInn/is-docker |
| `is-wsl` | 0.4.0 | App/Installer | https://github.com/TheLarkInn/is-wsl |
| `libm` | 0.2.16 | App/Installer | https://github.com/rust-lang/compiler-builtins |
| `libredox` | 0.1.25 | App/Installer | https://gitlab.redox-os.org/redox-os/libredox.git |
| `libsqlite3-sys` | 0.30.1 | App/Installer | https://github.com/rusqlite/rusqlite |
| `lopdf` | 0.48.0 | App/Installer | https://github.com/J-F-Liu/lopdf.git |
| `lru` | 0.19.2 | App/Installer | https://github.com/jeromefroe/lru-rs.git |
| `malloc_buf` | 0.0.6 | App/Installer | https://github.com/SSheldon/malloc_buf |
| `memoffset` | 0.6.5, 0.9.1 | App/Installer | https://github.com/Gilnaa/memoffset |
| `mindgrid` | 1.6.0 | App/Installer | — |
| `nix` | 0.25.1, 0.29.0, 0.32.0 | App/Installer | https://github.com/nix-rust/nix |
| `nom` | 8.0.0 | App/Installer | https://github.com/rust-bakery/nom |
| `objc` | 0.2.7 | App/Installer | http://github.com/SSheldon/rust-objc |
| `objc-sys` | 0.3.5 | App/Installer | https://github.com/madsmtm/objc2 |
| `objc2` | 0.5.3, 0.6.5 | App/Installer | https://github.com/madsmtm/objc2 |
| `objc2-app-kit` | 0.2.2 | App/Installer | https://github.com/madsmtm/objc2 |
| `objc2-cloud-kit` | 0.2.2 | App/Installer | https://github.com/madsmtm/objc2 |
| `objc2-contacts` | 0.2.2 | App/Installer | https://github.com/madsmtm/objc2 |
| `objc2-core-data` | 0.2.2 | App/Installer | https://github.com/madsmtm/objc2 |
| `objc2-core-image` | 0.2.2 | App/Installer | https://github.com/madsmtm/objc2 |
| `objc2-core-location` | 0.2.2 | App/Installer | https://github.com/madsmtm/objc2 |
| `objc2-encode` | 4.1.0 | App/Installer | https://github.com/madsmtm/objc2 |
| `objc2-foundation` | 0.2.2, 0.3.2 | App/Installer | https://github.com/madsmtm/objc2 |
| `objc2-link-presentation` | 0.2.2 | App/Installer | https://github.com/madsmtm/objc2 |
| `objc2-metal` | 0.2.2 | App/Installer | https://github.com/madsmtm/objc2 |
| `objc2-quartz-core` | 0.2.2 | App/Installer | https://github.com/madsmtm/objc2 |
| `objc2-symbols` | 0.2.2 | App/Installer | https://github.com/madsmtm/objc2 |
| `objc2-ui-kit` | 0.2.2 | App/Installer | https://github.com/madsmtm/objc2 |
| `objc2-uniform-type-identifiers` | 0.2.2 | App/Installer | https://github.com/madsmtm/objc2 |
| `objc2-user-notifications` | 0.2.2 | App/Installer | https://github.com/madsmtm/objc2 |
| `open` | 5.4.5 | App/Installer | https://github.com/Byron/open-rs |
| `orbclient` | 0.3.55 | App/Installer | https://gitlab.redox-os.org/redox-os/orbclient |
| `ordered-float` | 4.6.0 | App/Installer | https://github.com/reem/rust-ordered-float |
| `pico-args` | 0.5.0 | App/Installer | https://github.com/RazrFalcon/pico-args |
| `portable-pty` | 0.8.1 | App/Installer | https://github.com/wez/wezterm |
| `quick-xml` | 0.30.0, 0.41.0 | App/Installer | https://github.com/tafia/quick-xml |
| `redox_syscall` | 0.4.1, 0.5.18, 0.9.5 | App/Installer | https://gitlab.redox-os.org/redox-os/syscall |
| `redox_users` | 0.5.3 | App/Installer | https://gitlab.redox-os.org/redox-os/users |
| `rfd` | 0.15.4 | App/Installer | https://github.com/PolyMeilex/rfd |
| `rgb` | 0.8.53 | App/Installer | https://github.com/kornelski/rust-rgb |
| `rusqlite` | 0.32.1 | App/Installer | https://github.com/rusqlite/rusqlite |
| `rust-fontconfig` | 5.4.0 | App/Installer | https://github.com/fschutt/rust-fontconfig |
| `rustybuzz` | 0.20.1 | App/Installer | https://github.com/harfbuzz/rustybuzz |
| `sctk-adwaita` | 0.10.1 | App/Installer | https://github.com/PolyMeilex/sctk-adwaita |
| `serial` | 0.4.0 | App/Installer | https://github.com/dcuddeback/serial-rs |
| `serial-core` | 0.4.0 | App/Installer | https://github.com/dcuddeback/serial-rs |
| `serial-unix` | 0.4.0 | App/Installer | https://github.com/dcuddeback/serial-rs |
| `serial-windows` | 0.4.0 | App/Installer | https://github.com/dcuddeback/serial-rs |
| `simd-adler32` | 0.3.10 | App/Installer | https://github.com/mcountryman/simd-adler32 |
| `slab` | 0.4.12 | App/Installer | https://github.com/tokio-rs/slab |
| `smithay-client-toolkit` | 0.19.2, 0.20.0 | App/Installer | https://github.com/smithay/client-toolkit |
| `smithay-clipboard` | 0.7.3 | App/Installer | https://github.com/smithay/smithay-clipboard |
| `strict-num` | 0.1.1 | App/Installer | https://github.com/RazrFalcon/strict-num |
| `strum` | 0.26.3 | App/Installer | https://github.com/Peternator7/strum |
| `strum_macros` | 0.26.4 | App/Installer | https://github.com/Peternator7/strum |
| `synstructure` | 0.14.0 | App/Installer | https://github.com/mystor/synstructure |
| `taffy` | 0.10.1 | App/Installer | https://github.com/DioxusLabs/taffy |
| `termios` | 0.2.2 | App/Installer | https://github.com/dcuddeback/termios-rs |
| `tiff` | 0.11.3 | App/Installer | https://github.com/image-rs/image-tiff |
| `tokio` | 1.54.2 | App/Installer | https://github.com/tokio-rs/tokio |
| `tracing` | 0.1.45 | App/Installer | https://github.com/tokio-rs/tracing |
| `tracing-attributes` | 0.1.32 | App/Installer | https://github.com/tokio-rs/tracing |
| `tracing-core` | 0.1.37 | App/Installer | https://github.com/tokio-rs/tracing |
| `uds_windows` | 1.2.1 | App/Installer | https://github.com/haraldh/rust_uds_windows |
| `urlencoding` | 2.1.3 | App/Installer | https://github.com/kornelski/rust_urlencoding |
| `wayland-backend` | 0.3.17 | App/Installer | https://github.com/smithay/wayland-rs |
| `wayland-client` | 0.31.15 | App/Installer | https://github.com/smithay/wayland-rs |
| `wayland-csd-frame` | 0.3.0 | App/Installer | https://github.com/rust-windowing/wayland-csd-frame |
| `wayland-cursor` | 0.31.14 | App/Installer | https://github.com/smithay/wayland-rs |
| `wayland-protocols` | 0.32.13 | App/Installer | https://github.com/smithay/wayland-rs |
| `wayland-protocols-experimental` | 20250721.0.1 | App/Installer | https://github.com/smithay/wayland-rs |
| `wayland-protocols-misc` | 0.3.12 | App/Installer | https://github.com/smithay/wayland-rs |
| `wayland-protocols-plasma` | 0.3.12 | App/Installer | https://github.com/smithay/wayland-rs |
| `wayland-protocols-wlr` | 0.3.12 | App/Installer | https://github.com/smithay/wayland-rs |
| `wayland-scanner` | 0.31.11 | App/Installer | https://github.com/smithay/wayland-rs |
| `wayland-sys` | 0.31.11 | App/Installer | https://github.com/smithay/wayland-rs |
| `winnow` | 1.0.5 | App/Installer | https://github.com/winnow-rs/winnow |
| `winreg` | 0.10.1 | App/Installer | https://github.com/gentoo90/winreg-rs |
| `x11-dl` | 2.21.0 | App/Installer | https://github.com/AltF02/x11-rs.git |
| `xcursor` | 0.3.12 | App/Installer | https://github.com/esposm03/xcursor-rs |
| `xdg-home` | 1.3.0 | App/Installer | https://github.com/zeenix/xdg-home |
| `xkbcommon-dl` | 0.4.2 | App/Installer | https://github.com/rust-windowing/xkbcommon-dl |
| `xmlwriter` | 0.1.0 | App/Installer | https://github.com/RazrFalcon/xmlwriter |
| `zbus` | 4.4.0, 5.19.0 | App/Installer | https://github.com/dbus2/zbus/ |
| `zbus-lockstep` | 0.4.4 | App/Installer | https://github.com/luukvanderduim/zbus-lockstep |
| `zbus-lockstep-macros` | 0.4.4 | App/Installer | https://github.com/luukvanderduim/zbus-lockstep |
| `zbus_macros` | 4.4.0, 5.19.0 | App/Installer | https://github.com/dbus2/zbus/ |
| `zbus_names` | 3.0.0, 4.3.5 | App/Installer | https://github.com/dbus2/zbus/ |
| `zbus_xml` | 4.0.0 | App/Installer | https://github.com/dbus2/zbus/ |
| `zcheapstr` | 1.4.0 | App/Installer | https://github.com/z-galaxy/zcheapstr/ |
| `zip` | 9.10.0 | App/Installer | https://github.com/zip-rs/zip2 |
| `zmij` | 1.0.23 | App/Installer | https://github.com/dtolnay/zmij |
| `zvariant` | 4.2.0, 5.15.1 | App/Installer | https://github.com/dbus2/zbus/ |
| `zvariant_derive` | 4.2.0, 5.15.1 | App/Installer | https://github.com/dbus2/zbus/ |
| `zvariant_utils` | 2.1.0, 4.2.0 | App/Installer | https://github.com/dbus2/zbus/ |

## MIT OR Unlicense (6)

| Crate | Version(en) | Enthalten in | Repository |
|---|---|---|---|
| `aho-corasick` | 1.1.5 | App/Installer | https://github.com/BurntSushi/aho-corasick |
| `byteorder-lite` | 0.1.0 | App/Installer | https://github.com/image-rs/byteorder-lite |
| `fst` | 0.4.7 | App/Installer | https://github.com/BurntSushi/fst |
| `memchr` | 2.8.4 | App/Installer | https://github.com/BurntSushi/memchr |
| `termcolor` | 1.4.1 | App/Installer | https://github.com/BurntSushi/termcolor |
| `winapi-util` | 0.1.11 | App/Installer | https://github.com/BurntSushi/winapi-util |

## MPL-2.0 (2)

| Crate | Version(en) | Enthalten in | Repository |
|---|---|---|---|
| `azul-simplecss` | 0.2.3 | App/Installer | https://github.com/fschutt/simplecss |
| `option-ext` | 0.2.0 | App/Installer | https://github.com/soc/option-ext.git |

## Unicode-3.0 (18)

| Crate | Version(en) | Enthalten in | Repository |
|---|---|---|---|
| `icu_collections` | 2.4.0 | App/Installer | https://github.com/unicode-org/icu4x |
| `icu_locale_core` | 2.4.0 | App/Installer | https://github.com/unicode-org/icu4x |
| `icu_normalizer` | 2.4.0 | App/Installer | https://github.com/unicode-org/icu4x |
| `icu_normalizer_data` | 2.4.0 | App/Installer | https://github.com/unicode-org/icu4x |
| `icu_properties` | 2.4.0 | App/Installer | https://github.com/unicode-org/icu4x |
| `icu_properties_data` | 2.4.0 | App/Installer | https://github.com/unicode-org/icu4x |
| `icu_provider` | 2.4.0 | App/Installer | https://github.com/unicode-org/icu4x |
| `litemap` | 0.8.3 | App/Installer | https://github.com/unicode-org/icu4x |
| `potential_utf` | 0.1.6 | App/Installer | https://github.com/unicode-org/icu4x |
| `tinystr` | 0.8.5 | App/Installer | https://github.com/unicode-org/icu4x |
| `writeable` | 0.6.4 | App/Installer | https://github.com/unicode-org/icu4x |
| `yoke` | 0.8.4 | App/Installer | https://github.com/unicode-org/icu4x |
| `yoke-derive` | 0.8.4 | App/Installer | https://github.com/unicode-org/icu4x |
| `zerofrom` | 0.1.8 | App/Installer | https://github.com/unicode-org/icu4x |
| `zerofrom-derive` | 0.1.8 | App/Installer | https://github.com/unicode-org/icu4x |
| `zerotrie` | 0.2.5 | App/Installer | https://github.com/unicode-org/icu4x |
| `zerovec` | 0.11.9 | App/Installer | https://github.com/unicode-org/icu4x |
| `zerovec-derive` | 0.11.7 | App/Installer | https://github.com/unicode-org/icu4x |

## Zlib (3)

| Crate | Version(en) | Enthalten in | Repository |
|---|---|---|---|
| `foldhash` | 0.1.5 | App/Installer | https://github.com/orlp/foldhash |
| `slotmap` | 1.1.1 | App/Installer | https://github.com/orlp/slotmap |
| `zlib-rs` | 0.6.10 | App/Installer | https://github.com/trifectatechfoundation/zlib-rs |
