# Third-Party-Lizenzen (Abhängigkeits-Lizenzbericht)

Erstellt mit `cargo-license 0.7.0` (`cargo license --avoid-build-deps --avoid-dev-deps`) für MindGrid v1.1.11 — App und Installer, alle direkten und transitiven Abhängigkeiten.

> **Nachtrag (v1.5.3+):** Mit den Features PDF-Export und Globaler Hotkey kamen die direkten Abhängigkeiten `printpdf 0.14` (Lizenz: MIT AND BSD-3-Clause) und `global-hotkey 0.11` (Lizenz: Apache-2.0 OR MIT) sowie deren transitive Abhängigkeiten hinzu. Eine erneute Prüfung mit `cargo license --avoid-build-deps --avoid-dev-deps` ergab **keine starken Copyleft-Lizenzen (GPL/AGPL)**; neu hinzu gekommen ist `azul-simplecss` unter MPL-2.0 (dateiweises Copyleft, gleiche Kategorie wie das bereits erwähnte `option-ext`) sowie über `printpdf` einige permissive Lizenzen (u. a. CDLA-Permissive-2.0, BSD-3-Clause). `r-efi` bleibt bei der MIT-Option. Der vollständige Bericht unten sollte bei Gelegenheit mit `cargo-license` neu generiert werden.

**425 Crates** insgesamt. Die Verteilung ist unten nach Lizenz gruppiert; es gibt keine starken Copyleft-Lizenzen (GPL/AGPL). Details zur Einordnung: `r-efi` bietet optional LGPL-2.1 an, steht aber alternativ unter MIT/Apache-2.0 (gewählt wird hier die MIT-Option); `option-ext` und `webpki-roots` stehen unter MPL-2.0 (dateiweises Copyleft, uneingeschränkte Nutzung und Weitergabe erlaubt); `epaint_default_fonts` bündelt Schriften unter OFL-1.1 und Ubuntu-font-1.0.


## (Apache-2.0 OR MIT) AND OFL-1.1 AND Ubuntu-font-1.0 (1)

| Crate | Version(en) | Enthalten in | Repository |
|---|---|---|---|
| `epaint_default_fonts` | 0.31.1 | App/Installer | https://github.com/emilk/egui/tree/master/crates/epaint_default_fonts |

## (Apache-2.0 OR MIT) AND Unicode-3.0 (1)

| Crate | Version(en) | Enthalten in | Repository |
|---|---|---|---|
| `unicode-ident` | 1.0.27 | App/Installer | https://github.com/dtolnay/unicode-ident |

## 0BSD OR Apache-2.0 OR MIT (1)

| Crate | Version(en) | Enthalten in | Repository |
|---|---|---|---|
| `adler2` | 2.0.1 | App/Installer | https://github.com/oyvindln/adler2 |

## Apache-2.0 (14)

| Crate | Version(en) | Enthalten in | Repository |
|---|---|---|---|
| `ab_glyph` | 0.2.32 | App/Installer | https://github.com/alexheretic/ab-glyph |
| `ab_glyph_rasterizer` | 0.1.10 | App/Installer | https://github.com/alexheretic/ab-glyph |
| `accesskit_winit` | 0.23.1 | App/Installer | https://github.com/AccessKit/accesskit |
| `alacritty_terminal` | 0.25.1 | App | https://github.com/alacritty/alacritty |
| `codespan-reporting` | 0.11.1 | App/Installer | https://github.com/brendanzab/codespan |
| `gethostname` | 1.1.0 | App/Installer | https://codeberg.org/swsnr/gethostname.rs.git |
| `glutin` | 0.32.3 | App/Installer | https://github.com/rust-windowing/glutin |
| `glutin_egl_sys` | 0.7.1 | App/Installer | https://github.com/rust-windowing/glutin |
| `glutin_glx_sys` | 0.6.1 | App/Installer | https://github.com/rust-windowing/glutin |
| `glutin_wgl_sys` | 0.6.1 | App/Installer | https://github.com/rust-windowing/glutin |
| `owned_ttf_parser` | 0.25.1 | App/Installer | https://github.com/alexheretic/owned-ttf-parser |
| `spirv` | 0.3.0+sdk-1.3.268.0 | App/Installer | https://github.com/gfx-rs/rspirv |
| `winit` | 0.30.13 | App/Installer | https://github.com/rust-windowing/winit |
| `zopfli` | 0.8.4 | App | https://github.com/zopfli-rs/zopfli |

## Apache-2.0 AND ISC (1)

| Crate | Version(en) | Enthalten in | Repository |
|---|---|---|---|
| `ring` | 0.17.14 | App | https://github.com/briansmith/ring |

## Apache-2.0 AND MIT (1)

| Crate | Version(en) | Enthalten in | Repository |
|---|---|---|---|
| `dpi` | 0.1.2 | App/Installer | https://github.com/rust-windowing/winit |

## Apache-2.0 OR Apache-2.0 WITH LLVM-exception OR MIT (6)

| Crate | Version(en) | Enthalten in | Repository |
|---|---|---|---|
| `linux-raw-sys` | 0.12.1 | App/Installer | https://github.com/sunfishcode/linux-raw-sys |
| `rustix` | 1.1.6 | App/Installer | https://github.com/bytecodealliance/rustix |
| `rustix-openpty` | 0.2.0 | App | https://github.com/sunfishcode/rustix-openpty |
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
| `moxcms` | 0.8.1 | App/Installer | https://github.com/awxkee/moxcms.git |
| `pxfm` | 0.1.30 | App/Installer | https://github.com/awxkee/pxfm |

## Apache-2.0 OR BSD-3-Clause OR MIT (2)

| Crate | Version(en) | Enthalten in | Repository |
|---|---|---|---|
| `num_enum` | 0.7.6 | App/Installer | https://github.com/illicitonion/num_enum |
| `num_enum_derive` | 0.7.6 | App/Installer | https://github.com/illicitonion/num_enum |

## Apache-2.0 OR CC0-1.0 OR MIT-0 (1)

| Crate | Version(en) | Enthalten in | Repository |
|---|---|---|---|
| `constant_time_eq` | 0.6.2 | App | https://codeberg.org/cesarb/constant_time_eq |

## Apache-2.0 OR ISC OR MIT (1)

| Crate | Version(en) | Enthalten in | Repository |
|---|---|---|---|
| `rustls` | 0.23.48 | App | https://github.com/rustls/rustls |

## Apache-2.0 OR LGPL-2.1-or-later OR MIT (1)

| Crate | Version(en) | Enthalten in | Repository |
|---|---|---|---|
| `r-efi` | 6.0.0 | App/Installer | https://github.com/r-efi/r-efi |

## Apache-2.0 OR MIT (236)

| Crate | Version(en) | Enthalten in | Repository |
|---|---|---|---|
| `accesskit` | 0.17.1 | App/Installer | https://github.com/AccessKit/accesskit |
| `accesskit_atspi_common` | 0.10.1 | App/Installer | https://github.com/AccessKit/accesskit |
| `accesskit_consumer` | 0.26.0 | App/Installer | https://github.com/AccessKit/accesskit |
| `accesskit_macos` | 0.18.1 | App/Installer | https://github.com/AccessKit/accesskit |
| `accesskit_unix` | 0.13.1 | App/Installer | https://github.com/AccessKit/accesskit |
| `accesskit_windows` | 0.24.1 | App/Installer | https://github.com/AccessKit/accesskit |
| `ahash` | 0.8.14 | App/Installer | https://github.com/tkaitchuck/ahash |
| `android-activity` | 0.6.1 | App/Installer | https://github.com/rust-mobile/android-activity |
| `android_system_properties` | 0.1.6 | App/Installer | https://github.com/nical/android_system_properties |
| `anyhow` | 1.0.105 | App | https://github.com/dtolnay/anyhow |
| `arboard` | 3.7.0 | App/Installer | https://github.com/1Password/arboard |
| `arrayvec` | 0.7.8 | App/Installer | https://github.com/bluss/arrayvec |
| `as-raw-xcb-connection` | 1.0.1 | App/Installer | https://github.com/psychon/as-raw-xcb-connection |
| `ash` | 0.38.0+1.3.281 | App/Installer | https://github.com/ash-rs/ash |
| `async-broadcast` | 0.7.2 | App/Installer | https://github.com/smol-rs/async-broadcast |
| `async-channel` | 2.5.0 | App/Installer | https://github.com/smol-rs/async-channel |
| `async-executor` | 1.14.1 | App/Installer | https://github.com/smol-rs/async-executor |
| `async-fs` | 2.2.0 | App/Installer | https://github.com/smol-rs/async-fs |
| `async-io` | 2.6.0 | App/Installer | https://github.com/smol-rs/async-io |
| `async-lock` | 3.5.0 | App/Installer | https://github.com/smol-rs/async-lock |
| `async-net` | 2.0.0 | App/Installer | https://github.com/smol-rs/async-net |
| `async-process` | 2.5.0 | App/Installer | https://github.com/smol-rs/async-process |
| `async-recursion` | 1.2.0 | App/Installer | https://github.com/dcchut/async-recursion |
| `async-signal` | 0.2.14 | App/Installer | https://github.com/smol-rs/async-signal |
| `async-task` | 4.7.1 | App/Installer | https://github.com/smol-rs/async-task |
| `async-trait` | 0.1.92 | App/Installer | https://github.com/dtolnay/async-trait |
| `atomic-waker` | 1.1.2 | App/Installer | https://github.com/smol-rs/atomic-waker |
| `atspi` | 0.22.0 | App/Installer | https://github.com/odilia-app/atspi |
| `atspi-common` | 0.6.0 | App/Installer | https://github.com/odilia-app/atspi |
| `atspi-connection` | 0.6.0 | App/Installer | https://github.com/odilia-app/atspi/ |
| `atspi-proxies` | 0.6.0 | App/Installer | https://github.com/odilia-app/atspi |
| `base64` | 0.22.1 | App | https://github.com/marshallpierce/rust-base64 |
| `bit-set` | 0.8.0 | App/Installer | https://github.com/contain-rs/bit-set |
| `bit-vec` | 0.8.0 | App/Installer | https://github.com/contain-rs/bit-vec |
| `bitflags` | 2.13.2 | App/Installer | https://github.com/bitflags/bitflags |
| `block-buffer` | 0.10.4 | App/Installer | https://github.com/RustCrypto/utils |
| `blocking` | 1.7.0 | App/Installer | https://github.com/smol-rs/blocking |
| `bumpalo` | 3.20.4 | App/Installer | https://github.com/fitzgen/bumpalo |
| `cfg-if` | 1.0.5 | App/Installer | https://github.com/rust-lang/cfg-if |
| `cgl` | 0.3.2 | App/Installer | https://github.com/servo/cgl-rs |
| `chrono` | 0.4.45 | App | https://github.com/chronotope/chrono |
| `concurrent-queue` | 2.5.0 | App/Installer | https://github.com/smol-rs/concurrent-queue |
| `core-foundation` | 0.9.4 | App/Installer | https://github.com/servo/core-foundation-rs |
| `core-foundation-sys` | 0.8.7 | App/Installer | https://github.com/servo/core-foundation-rs |
| `core-graphics` | 0.23.2 | App/Installer | https://github.com/servo/core-foundation-rs |
| `core-graphics-types` | 0.1.3 | App/Installer | https://github.com/servo/core-foundation-rs |
| `cpufeatures` | 0.2.17 | App/Installer | https://github.com/RustCrypto/utils |
| `crc32fast` | 1.5.6 | App/Installer | https://github.com/srijs/rust-crc32fast |
| `crossbeam-utils` | 0.8.23 | App/Installer | https://github.com/crossbeam-rs/crossbeam |
| `crypto-common` | 0.1.7 | App/Installer | https://github.com/RustCrypto/traits |
| `digest` | 0.10.7 | App/Installer | https://github.com/RustCrypto/traits |
| `directories` | 6.0.0 | App | https://github.com/soc/directories-rs |
| `dirs-sys` | 0.5.0 | App | https://github.com/dirs-dev/dirs-sys-rs |
| `displaydoc` | 0.2.7 | App/Installer | https://github.com/yaahc/displaydoc |
| `document-features` | 0.2.12 | App/Installer | https://github.com/slint-ui/document-features |
| `downcast-rs` | 1.2.1 | App/Installer | https://github.com/marcianx/downcast-rs |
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
| `event-listener` | 5.4.2 | App/Installer | https://github.com/smol-rs/event-listener |
| `event-listener-strategy` | 0.5.4 | App/Installer | https://github.com/smol-rs/event-listener-strategy |
| `fallible-iterator` | 0.3.0 | App | https://github.com/sfackler/rust-fallible-iterator |
| `fallible-streaming-iterator` | 0.1.9 | App | https://github.com/sfackler/fallible-streaming-iterator |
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
| `futures-lite` | 2.6.1 | App/Installer | https://github.com/smol-rs/futures-lite |
| `futures-macro` | 0.3.34 | App/Installer | https://github.com/rust-lang/futures-rs |
| `futures-sink` | 0.3.34 | App/Installer | https://github.com/rust-lang/futures-rs |
| `futures-task` | 0.3.34 | App/Installer | https://github.com/rust-lang/futures-rs |
| `futures-util` | 0.3.34 | App/Installer | https://github.com/rust-lang/futures-rs |
| `getrandom` | 0.4.3 | App/Installer | https://github.com/rust-random/getrandom |
| `gif` | 0.14.2 | App/Installer | https://github.com/image-rs/image-gif |
| `gpu-alloc` | 0.6.2 | App/Installer | https://github.com/zakarumych/gpu-alloc |
| `gpu-alloc-types` | 0.3.1 | App/Installer | https://github.com/zakarumych/gpu-alloc |
| `gpu-descriptor` | 0.3.2 | App/Installer | https://github.com/zakarumych/gpu-descriptor |
| `gpu-descriptor-types` | 0.2.0 | App/Installer | https://github.com/zakarumych/gpu-descriptor |
| `half` | 2.7.1 | App/Installer | https://github.com/VoidStarKat/half-rs |
| `hashbrown` | 0.17.2 | App/Installer | https://github.com/rust-lang/hashbrown |
| `hashlink` | 0.9.1 | App | https://github.com/kyren/hashlink |
| `heck` | 0.5.0 | App/Installer | https://github.com/withoutboats/heck |
| `hermit-abi` | 0.5.3 | App/Installer | https://github.com/hermit-os/hermit-rs |
| `hex` | 0.4.3 | App/Installer | https://github.com/KokaKiwi/rust-hex |
| `home` | 0.5.12 | App | https://github.com/rust-lang/cargo |
| `iana-time-zone` | 0.1.65 | App | https://github.com/strawlab/iana-time-zone |
| `iana-time-zone-haiku` | 0.1.2 | App | https://github.com/strawlab/iana-time-zone |
| `idna` | 1.1.0 | App/Installer | https://github.com/servo/rust-url/ |
| `idna_adapter` | 1.2.2 | App/Installer | https://github.com/hsivonen/idna_adapter |
| `image` | 0.25.10 | App/Installer | https://github.com/image-rs/image |
| `image-webp` | 0.2.5 | App/Installer | https://github.com/image-rs/image-webp |
| `immutable-chunkmap` | 2.1.5 | App/Installer | https://github.com/estokes/immutable-chunkmap |
| `indexmap` | 2.14.2 | App/Installer | https://github.com/indexmap-rs/indexmap |
| `itoa` | 1.0.19 | App | https://github.com/dtolnay/itoa |
| `jni` | 0.22.4 | App/Installer | https://github.com/jni-rs/jni-rs |
| `jni-macros` | 0.22.4 | App/Installer | https://github.com/jni-rs/jni-rs |
| `jni-sys` | 0.4.1 | App/Installer | https://github.com/jni-rs/jni-sys |
| `jni-sys-macros` | 0.4.1 | App/Installer | https://github.com/jni-rs/jni-sys |
| `js-sys` | 0.3.107 | App/Installer | https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/js-sys |
| `khronos-egl` | 6.0.0 | App/Installer | https://github.com/timothee-haudebourg/khronos-egl |
| `lazy_static` | 1.5.1 | App | https://github.com/rust-lang-nursery/lazy-static.rs |
| `libc` | 0.2.191 | App/Installer | https://github.com/rust-lang/libc |
| `litrs` | 1.1.0 | App/Installer | https://github.com/LukasKalbertodt/litrs |
| `lock_api` | 0.4.14 | App/Installer | https://github.com/Amanieu/parking_lot |
| `log` | 0.4.35 | App/Installer | https://github.com/rust-lang/log |
| `memmap2` | 0.9.12 | App/Installer | https://github.com/RazrFalcon/memmap2-rs |
| `metal` | 0.31.0 | App/Installer | https://github.com/gfx-rs/metal-rs |
| `miow` | 0.6.1 | App | https://github.com/yoshuawuyts/miow |
| `naga` | 24.0.0 | App/Installer | https://github.com/gfx-rs/wgpu/tree/trunk/naga |
| `ndk` | 0.9.0 | App/Installer | https://github.com/rust-mobile/ndk |
| `ndk-context` | 0.1.1 | App/Installer | https://github.com/rust-windowing/android-ndk-rs |
| `ndk-sys` | 0.6.0+11769913 | App/Installer | https://github.com/rust-mobile/ndk |
| `nohash-hasher` | 0.2.0 | App/Installer | https://github.com/paritytech/nohash-hasher |
| `num-traits` | 0.2.19 | App/Installer | https://github.com/rust-num/num-traits |
| `once_cell` | 1.21.4 | App/Installer | https://github.com/matklad/once_cell |
| `ordered-stream` | 0.2.0 | App/Installer | https://github.com/danieldg/ordered-stream |
| `parking` | 2.2.1 | App/Installer | https://github.com/smol-rs/parking |
| `parking_lot` | 0.12.5 | App/Installer | https://github.com/Amanieu/parking_lot |
| `parking_lot_core` | 0.9.12 | App/Installer | https://github.com/Amanieu/parking_lot |
| `paste` | 1.0.15 | App/Installer | https://github.com/dtolnay/paste |
| `percent-encoding` | 2.3.2 | App/Installer | https://github.com/servo/rust-url/ |
| `pin-project` | 1.2.0 | App/Installer | https://github.com/taiki-e/pin-project |
| `pin-project-internal` | 1.2.0 | App/Installer | https://github.com/taiki-e/pin-project |
| `pin-project-lite` | 0.2.18 | App/Installer | https://github.com/taiki-e/pin-project-lite |
| `pin-utils` | 0.1.1 | App | https://github.com/rust-lang/pin-utils |
| `piper` | 0.2.5 | App/Installer | https://github.com/smol-rs/piper |
| `plain` | 0.2.3 | App/Installer | https://github.com/randomites/plain |
| `png` | 0.18.1 | App/Installer | https://github.com/image-rs/image-png |
| `polling` | 3.11.0 | App/Installer | https://github.com/smol-rs/polling |
| `pollster` | 0.4.0 | App/Installer | https://github.com/zesterer/pollster |
| `ppv-lite86` | 0.2.21 | App/Installer | https://github.com/cryptocorrosion/cryptocorrosion |
| `proc-macro-crate` | 3.5.0 | App/Installer | https://github.com/bkchr/proc-macro-crate |
| `proc-macro2` | 1.0.107 | App/Installer | https://github.com/dtolnay/proc-macro2 |
| `profiling` | 1.0.18 | App/Installer | https://github.com/aclysma/profiling |
| `quick-error` | 2.0.1 | App/Installer | http://github.com/tailhook/quick-error |
| `quote` | 1.0.47 | App/Installer | https://github.com/dtolnay/quote |
| `rand` | 0.9.5 | App/Installer | https://github.com/rust-random/rand |
| `rand_chacha` | 0.9.0 | App/Installer | https://github.com/rust-random/rand |
| `rand_core` | 0.9.5 | App/Installer | https://github.com/rust-random/rand |
| `regex-automata` | 0.4.19 | App | https://github.com/rust-lang/regex |
| `regex-syntax` | 0.8.12 | App | https://github.com/rust-lang/regex |
| `renderdoc-sys` | 1.1.0 | App/Installer | https://github.com/ebkalderon/renderdoc-rs |
| `rustc-hash` | 2.1.3 | App/Installer | https://github.com/rust-lang/rustc-hash |
| `rustls-pki-types` | 1.16.0 | App | https://github.com/rustls/pki-types |
| `rustversion` | 1.0.23 | App/Installer | https://github.com/dtolnay/rustversion |
| `scoped-tls` | 1.0.1 | App/Installer | https://github.com/alexcrichton/scoped-tls |
| `scopeguard` | 1.2.0 | App/Installer | https://github.com/bluss/scopeguard |
| `serde` | 1.0.229 | App/Installer | https://github.com/serde-rs/serde |
| `serde_core` | 1.0.229 | App/Installer | https://github.com/serde-rs/serde |
| `serde_derive` | 1.0.229 | App/Installer | https://github.com/serde-rs/serde |
| `serde_json` | 1.0.154 | App | https://github.com/serde-rs/json |
| `serde_repr` | 0.1.21 | App/Installer | https://github.com/dtolnay/serde-repr |
| `sha1` | 0.10.7 | App/Installer | https://github.com/RustCrypto/hashes |
| `sha2` | 0.10.9 | App | https://github.com/RustCrypto/hashes |
| `shared_library` | 0.1.9 | App | https://github.com/tomaka/shared_library/ |
| `shell-words` | 1.1.1 | App | https://github.com/tmiasko/shell-words |
| `signal-hook` | 0.3.18 | App | https://github.com/vorner/signal-hook |
| `signal-hook-registry` | 1.4.8 | App/Installer | https://github.com/vorner/signal-hook |
| `simd_cesu8` | 1.2.0 | App/Installer | https://github.com/seancroach/simd_cesu8 |
| `simdutf8` | 0.1.5 | App/Installer | https://github.com/rusticstuff/simdutf8 |
| `smallvec` | 1.16.6 | App/Installer | https://github.com/smallvec/smallvec |
| `smol_str` | 0.2.2 | App/Installer | https://github.com/rust-analyzer/smol_str |
| `stable_deref_trait` | 1.2.1 | App/Installer | https://github.com/storyyeller/stable_deref_trait |
| `static_assertions` | 1.1.0 | App/Installer | https://github.com/nvzqz/static-assertions-rs |
| `syn` | 3.0.10 | App/Installer | https://github.com/dtolnay/syn |
| `tempfile` | 3.27.0 | App/Installer | https://github.com/Stebalien/tempfile |
| `thiserror` | 2.0.21 | App/Installer | https://github.com/dtolnay/thiserror |
| `thiserror-impl` | 2.0.21 | App/Installer | https://github.com/dtolnay/thiserror |
| `toml_datetime` | 1.1.3+spec-1.1.0 | App/Installer | https://github.com/toml-rs/toml |
| `toml_edit` | 0.25.21+spec-1.1.0 | App/Installer | https://github.com/toml-rs/toml |
| `toml_parser` | 1.1.7+spec-1.1.0 | App/Installer | https://github.com/toml-rs/toml |
| `ttf-parser` | 0.25.1 | App/Installer | https://github.com/harfbuzz/ttf-parser |
| `type-map` | 0.5.1 | App/Installer | https://github.com/kardeiz/type-map |
| `typed-path` | 0.13.0 | App | https://github.com/chipsenkbeil/typed-path |
| `typenum` | 1.20.1 | App/Installer | https://github.com/paholg/typenum |
| `unicode-segmentation` | 1.13.3 | App/Installer | https://github.com/unicode-rs/unicode-segmentation |
| `unicode-width` | 0.1.14, 0.2.3 | App/Installer | https://github.com/unicode-rs/unicode-width |
| `unicode-xid` | 0.2.6 | App/Installer | https://github.com/unicode-rs/unicode-xid |
| `ureq` | 2.12.1 | App | https://github.com/algesten/ureq |
| `url` | 2.5.9 | App/Installer | https://github.com/servo/rust-url |
| `utf8_iter` | 1.1.0 | App/Installer | https://github.com/hsivonen/utf8_iter |
| `utf_types` | 1.0.0 | App/Installer | https://github.com/hsivonen/utf_types |
| `uuid` | 1.29.3 | App/Installer | https://github.com/uuid-rs/uuid |
| `vte` | 0.15.0 | App | https://github.com/alacritty/vte |
| `wasm-bindgen` | 0.2.130 | App/Installer | https://github.com/wasm-bindgen/wasm-bindgen |
| `wasm-bindgen-futures` | 0.4.80 | App/Installer | https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/futures |
| `wasm-bindgen-macro` | 0.2.130 | App/Installer | https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/macro |
| `wasm-bindgen-macro-support` | 0.2.130 | App/Installer | https://github.com/wasm-bindgen/wasm-bindgen/tree/main/crates/macro-support |
| `wasm-bindgen-shared` | 0.2.130 | App/Installer | https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/shared |
| `web-sys` | 0.3.107 | App/Installer | https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/web-sys |
| `web-time` | 1.1.0 | App/Installer | https://github.com/daxpedda/web-time |
| `webbrowser` | 1.2.7 | App/Installer | https://github.com/amodm/webbrowser-rs |
| `weezl` | 0.1.12 | App/Installer | https://github.com/image-rs/weezl |
| `wgpu` | 24.0.5 | App/Installer | https://github.com/gfx-rs/wgpu |
| `wgpu-core` | 24.0.5 | App/Installer | https://github.com/gfx-rs/wgpu |
| `wgpu-hal` | 24.0.4 | App/Installer | https://github.com/gfx-rs/wgpu |
| `wgpu-types` | 24.0.0 | App/Installer | https://github.com/gfx-rs/wgpu |
| `winapi` | 0.3.9 | App/Installer | https://github.com/retep998/winapi-rs |
| `winapi-i686-pc-windows-gnu` | 0.4.0 | App/Installer | https://github.com/retep998/winapi-rs |
| `winapi-x86_64-pc-windows-gnu` | 0.4.0 | App/Installer | https://github.com/retep998/winapi-rs |
| `windows` | 0.58.0 | App/Installer | https://github.com/microsoft/windows-rs |
| `windows-core` | 0.58.0, 0.62.2 | App/Installer | https://github.com/microsoft/windows-rs |
| `windows-implement` | 0.58.0, 0.60.2 | App/Installer | https://github.com/microsoft/windows-rs |
| `windows-interface` | 0.58.0, 0.59.3 | App/Installer | https://github.com/microsoft/windows-rs |
| `windows-link` | 0.2.1 | App/Installer | https://github.com/microsoft/windows-rs |
| `windows-result` | 0.2.0, 0.4.1 | App/Installer | https://github.com/microsoft/windows-rs |
| `windows-strings` | 0.1.0, 0.5.1 | App/Installer | https://github.com/microsoft/windows-rs |
| `windows-sys` | 0.61.2 | App/Installer | https://github.com/microsoft/windows-rs |
| `windows-targets` | 0.52.6 | App/Installer | https://github.com/microsoft/windows-rs |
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
| `zeroize` | 1.9.2 | App | https://github.com/RustCrypto/utils |
| `zeroize_derive` | 1.5.0 | App | https://github.com/RustCrypto/utils |

## Apache-2.0 OR MIT OR Zlib (14)

| Crate | Version(en) | Enthalten in | Repository |
|---|---|---|---|
| `bytemuck` | 1.25.2 | App/Installer | https://github.com/Lokathor/bytemuck |
| `bytemuck_derive` | 1.12.1 | App/Installer | https://github.com/Lokathor/bytemuck |
| `cursor-icon` | 1.2.0 | App/Installer | https://github.com/rust-windowing/cursor-icon |
| `dispatch2` | 0.3.1 | App/Installer | https://github.com/madsmtm/objc2 |
| `glow` | 0.16.0 | App/Installer | https://github.com/grovesNL/glow |
| `miniz_oxide` | 0.9.1 | App/Installer | https://github.com/Frommi/miniz_oxide/tree/master/miniz_oxide |
| `objc2-app-kit` | 0.3.2 | App/Installer | https://github.com/madsmtm/objc2 |
| `objc2-core-foundation` | 0.3.2 | App/Installer | https://github.com/madsmtm/objc2 |
| `objc2-core-graphics` | 0.3.2 | App/Installer | https://github.com/madsmtm/objc2 |
| `objc2-io-surface` | 0.3.2 | App/Installer | https://github.com/madsmtm/objc2 |
| `raw-window-handle` | 0.6.2 | App/Installer | https://github.com/rust-windowing/raw-window-handle |
| `xkeysym` | 0.2.1 | App/Installer | https://github.com/notgull/xkeysym |
| `zune-core` | 0.5.3 | App/Installer | https://github.com/etemesi254/zune-image |
| `zune-jpeg` | 0.5.15 | App/Installer | https://github.com/etemesi254/zune-image/tree/dev/crates/zune-jpeg |

## BSD-2-Clause (1)

| Crate | Version(en) | Enthalten in | Repository |
|---|---|---|---|
| `arrayref` | 0.3.9 | App/Installer | https://github.com/droundy/arrayref |

## BSD-3-Clause (3)

| Crate | Version(en) | Enthalten in | Repository |
|---|---|---|---|
| `subtle` | 2.6.1 | App | https://github.com/dalek-cryptography/subtle |
| `tiny-skia` | 0.11.4 | App/Installer | https://github.com/RazrFalcon/tiny-skia |
| `tiny-skia-path` | 0.11.4 | App/Installer | https://github.com/RazrFalcon/tiny-skia/tree/master/path |

## BSL-1.0 (2)

| Crate | Version(en) | Enthalten in | Repository |
|---|---|---|---|
| `clipboard-win` | 5.4.3 | App/Installer | https://github.com/DoumanAsh/clipboard-win |
| `error-code` | 3.4.0 | App/Installer | https://github.com/DoumanAsh/error-code |

## CC0-1.0 (1)

| Crate | Version(en) | Enthalten in | Repository |
|---|---|---|---|
| `hexf-parse` | 0.2.1 | App/Installer | https://github.com/lifthrasiir/hexf |

## CDLA-Permissive-2.0 (1)

| Crate | Version(en) | Enthalten in | Repository |
|---|---|---|---|
| `webpki-roots` | 1.0.12 | App | https://github.com/rustls/webpki-roots |

## ISC (3)

| Crate | Version(en) | Enthalten in | Repository |
|---|---|---|---|
| `libloading` | 0.8.9 | App/Installer | https://github.com/nagisa/rust_libloading/ |
| `rustls-webpki` | 0.103.17 | App | https://github.com/rustls/webpki |
| `untrusted` | 0.9.0 | App | https://github.com/briansmith/untrusted |

## MIT (103)

| Crate | Version(en) | Enthalten in | Repository |
|---|---|---|---|
| `android-properties` | 0.2.2 | App/Installer | https://github.com/miklelappo/android-properties |
| `ashpd` | 0.11.1 | App/Installer | https://github.com/bilelmoussaoui/ashpd |
| `block` | 0.1.6 | App/Installer | http://github.com/SSheldon/rust-block |
| `block2` | 0.6.2 | App/Installer | https://github.com/madsmtm/objc2 |
| `bytes` | 1.12.2 | App/Installer | https://github.com/tokio-rs/bytes |
| `calloop` | 0.14.5 | App/Installer | https://github.com/Smithay/calloop |
| `calloop-wayland-source` | 0.4.1 | App/Installer | https://github.com/smithay/calloop-wayland-source |
| `color_quant` | 1.1.0 | App/Installer | https://github.com/image-rs/color_quant.git |
| `combine` | 4.6.9 | App/Installer | https://github.com/Marwes/combine |
| `crunchy` | 0.2.4 | App/Installer | https://github.com/eira-fransham/crunchy |
| `dispatch` | 0.2.0 | App/Installer | http://github.com/SSheldon/rust-dispatch |
| `dlib` | 0.5.3 | App/Installer | https://github.com/elinorbgr/dlib |
| `endi` | 1.1.1 | App/Installer | https://github.com/zeenix/endi |
| `fax` | 0.2.7 | App/Installer | https://github.com/pdf-rs/fax |
| `filedescriptor` | 0.8.3 | App | https://github.com/wezterm/wezterm |
| `generic-array` | 0.14.7 | App/Installer | https://github.com/fizyk20/generic-array.git |
| `glutin-winit` | 0.5.0 | App/Installer | https://github.com/rust-windowing/glutin |
| `ioctl-rs` | 0.1.6 | App | https://github.com/dcuddeback/ioctl-rs |
| `is-docker` | 0.2.0 | App | https://github.com/TheLarkInn/is-docker |
| `is-wsl` | 0.4.0 | App | https://github.com/TheLarkInn/is-wsl |
| `libredox` | 0.1.25 | App/Installer | https://gitlab.redox-os.org/redox-os/libredox.git |
| `libsqlite3-sys` | 0.30.1 | App | https://github.com/rusqlite/rusqlite |
| `malloc_buf` | 0.0.6 | App/Installer | https://github.com/SSheldon/malloc_buf |
| `memoffset` | 0.9.1 | App/Installer | https://github.com/Gilnaa/memoffset |
| `mindgrid` | 1.1.11 | App | https://github.com/Chris140280/MindGrid |
| `mindgrid-setup` | 1.1.11 | Installer | https://github.com/Chris140280/MindGrid |
| `nix` | 0.29.0, 0.32.0 | App/Installer | https://github.com/nix-rust/nix |
| `objc` | 0.2.7 | App/Installer | http://github.com/SSheldon/rust-objc |
| `objc-sys` | 0.3.5 | App/Installer | https://github.com/madsmtm/objc2 |
| `objc2` | 0.6.5 | App/Installer | https://github.com/madsmtm/objc2 |
| `objc2-cloud-kit` | 0.2.2 | App/Installer | https://github.com/madsmtm/objc2 |
| `objc2-contacts` | 0.2.2 | App/Installer | https://github.com/madsmtm/objc2 |
| `objc2-core-data` | 0.2.2 | App/Installer | https://github.com/madsmtm/objc2 |
| `objc2-core-image` | 0.2.2 | App/Installer | https://github.com/madsmtm/objc2 |
| `objc2-core-location` | 0.2.2 | App/Installer | https://github.com/madsmtm/objc2 |
| `objc2-encode` | 4.1.0 | App/Installer | https://github.com/madsmtm/objc2 |
| `objc2-foundation` | 0.3.2 | App/Installer | https://github.com/madsmtm/objc2 |
| `objc2-link-presentation` | 0.2.2 | App/Installer | https://github.com/madsmtm/objc2 |
| `objc2-metal` | 0.2.2 | App/Installer | https://github.com/madsmtm/objc2 |
| `objc2-quartz-core` | 0.2.2 | App/Installer | https://github.com/madsmtm/objc2 |
| `objc2-symbols` | 0.2.2 | App/Installer | https://github.com/madsmtm/objc2 |
| `objc2-ui-kit` | 0.2.2 | App/Installer | https://github.com/madsmtm/objc2 |
| `objc2-uniform-type-identifiers` | 0.2.2 | App/Installer | https://github.com/madsmtm/objc2 |
| `objc2-user-notifications` | 0.2.2 | App/Installer | https://github.com/madsmtm/objc2 |
| `open` | 5.4.5 | App | https://github.com/Byron/open-rs |
| `orbclient` | 0.3.55 | App/Installer | https://gitlab.redox-os.org/redox-os/orbclient |
| `ordered-float` | 4.6.0 | App/Installer | https://github.com/reem/rust-ordered-float |
| `portable-pty` | 0.8.1 | App | https://github.com/wez/wezterm |
| `quick-xml` | 0.41.0 | App/Installer | https://github.com/tafia/quick-xml |
| `redox_syscall` | 0.9.5 | App/Installer | https://gitlab.redox-os.org/redox-os/kernel |
| `redox_users` | 0.5.3 | App | https://gitlab.redox-os.org/redox-os/users |
| `rfd` | 0.15.4 | App/Installer | https://github.com/PolyMeilex/rfd |
| `rusqlite` | 0.32.1 | App | https://github.com/rusqlite/rusqlite |
| `sctk-adwaita` | 0.10.1 | App/Installer | https://github.com/PolyMeilex/sctk-adwaita |
| `serial` | 0.4.0 | App | https://github.com/dcuddeback/serial-rs |
| `serial-core` | 0.4.0 | App | https://github.com/dcuddeback/serial-rs |
| `serial-unix` | 0.4.0 | App | https://github.com/dcuddeback/serial-rs |
| `serial-windows` | 0.4.0 | App | https://github.com/dcuddeback/serial-rs |
| `simd-adler32` | 0.3.10 | App/Installer | https://github.com/mcountryman/simd-adler32 |
| `slab` | 0.4.12 | App/Installer | https://github.com/tokio-rs/slab |
| `smithay-client-toolkit` | 0.20.0 | App/Installer | https://github.com/smithay/client-toolkit |
| `smithay-clipboard` | 0.7.3 | App/Installer | https://github.com/smithay/smithay-clipboard |
| `strict-num` | 0.1.1 | App/Installer | https://github.com/RazrFalcon/strict-num |
| `strum` | 0.26.3 | App/Installer | https://github.com/Peternator7/strum |
| `strum_macros` | 0.26.4 | App/Installer | https://github.com/Peternator7/strum |
| `synstructure` | 0.14.0 | App/Installer | https://github.com/mystor/synstructure |
| `termios` | 0.2.2 | App | https://github.com/dcuddeback/termios-rs |
| `tiff` | 0.11.3 | App/Installer | https://github.com/image-rs/image-tiff |
| `tokio` | 1.54.1 | App/Installer | https://github.com/tokio-rs/tokio |
| `tracing` | 0.1.44 | App/Installer | https://github.com/tokio-rs/tracing |
| `tracing-attributes` | 0.1.31 | App/Installer | https://github.com/tokio-rs/tracing |
| `tracing-core` | 0.1.36 | App/Installer | https://github.com/tokio-rs/tracing |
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
| `winreg` | 0.10.1 | App | https://github.com/gentoo90/winreg-rs |
| `x11-dl` | 2.21.0 | App/Installer | https://github.com/AltF02/x11-rs.git |
| `xcursor` | 0.3.11 | App/Installer | https://github.com/esposm03/xcursor-rs |
| `xdg-home` | 1.3.0 | App/Installer | https://github.com/zeenix/xdg-home |
| `xkbcommon-dl` | 0.4.2 | App/Installer | https://github.com/rust-windowing/xkbcommon-dl |
| `zbus` | 5.19.0 | App/Installer | https://github.com/z-galaxy/zbus/ |
| `zbus-lockstep` | 0.4.4 | App/Installer | https://github.com/luukvanderduim/zbus-lockstep |
| `zbus-lockstep-macros` | 0.4.4 | App/Installer | https://github.com/luukvanderduim/zbus-lockstep |
| `zbus_macros` | 5.19.0 | App/Installer | https://github.com/z-galaxy/zbus/ |
| `zbus_names` | 4.3.5 | App/Installer | https://github.com/z-galaxy/zbus/ |
| `zbus_xml` | 4.0.0 | App/Installer | https://github.com/dbus2/zbus/ |
| `zcheapstr` | 1.4.0 | App/Installer | https://github.com/z-galaxy/zcheapstr/ |
| `zip` | 9.8.2 | App | https://github.com/zip-rs/zip2 |
| `zmij` | 1.0.23 | App | https://github.com/dtolnay/zmij |
| `zvariant` | 5.15.1 | App/Installer | https://github.com/z-galaxy/zbus/ |
| `zvariant_derive` | 5.15.1 | App/Installer | https://github.com/z-galaxy/zbus/ |
| `zvariant_utils` | 4.2.0 | App/Installer | https://github.com/z-galaxy/zbus/ |

## MIT OR Unlicense (5)

| Crate | Version(en) | Enthalten in | Repository |
|---|---|---|---|
| `aho-corasick` | 1.1.5 | App | https://github.com/BurntSushi/aho-corasick |
| `byteorder-lite` | 0.1.0 | App/Installer | https://github.com/image-rs/byteorder-lite |
| `memchr` | 2.8.3 | App/Installer | https://github.com/BurntSushi/memchr |
| `termcolor` | 1.4.1 | App/Installer | https://github.com/BurntSushi/termcolor |
| `winapi-util` | 0.1.11 | App/Installer | https://github.com/BurntSushi/winapi-util |

## MPL-2.0 (1)

| Crate | Version(en) | Enthalten in | Repository |
|---|---|---|---|
| `option-ext` | 0.2.0 | App | https://github.com/soc/option-ext.git |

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
| `zlib-rs` | 0.6.9 | App/Installer | https://github.com/trifectatechfoundation/zlib-rs |
