# Changelog

## [1.1.0](https://github.com/HungNguyenThac/rem-graph/compare/v1.0.0...v1.1.0) (2026-12-17)


### Features

* **site:** update Harbor 0.28.0 benchmarks, viewer screens, and sync 61.2% metrics across EN/VI/ZH ([661cd9d](https://github.com/HungNguyenThac/rem-graph/commit/661cd9de7d6cd5618318ecde990d06f7720861be))

## [1.0.0](https://github.com/HungNguyenThac/rem-graph/compare/v0.65.0...v1.0.0) (2026-12-17)


### Features

* agent benchmark improvements (Rust resolution, import-only caller filtering, 9.6 KB node budget, single-turn flows, opt-in SKILL.md, completeness footers) ([ea646b1](https://github.com/HungNguyenThac/rem-graph/commit/ea646b10ba985dc6a7d82fc811766bad2aa977de))
* **flow:** auto-inline clear top-1 flow in single-turn rem_graph_flow query ([edacb6b](https://github.com/HungNguyenThac/rem-graph/commit/edacb6be2258f80e79e9095c04ef60b3636b2cbe))
* **graph,mcp,cli:** exclude import-only callers by default and share caller partitioning ([2057fbc](https://github.com/HungNguyenThac/rem-graph/commit/2057fbcdc845edfea4a8f173b5512e0f54c8ef15))
* **installer,mcp,skills:** make SKILL.md opt-in (--with-skill), compact root instructions, and tighten guardrails ([901481f](https://github.com/HungNguyenThac/rem-graph/commit/901481ff2efa0cfea645a1bb5b67a461e6ce4119))
* **mcp:** add callers completeness and flow verified footers with authoritative guardrails ([00f52ea](https://github.com/HungNguyenThac/rem-graph/commit/00f52ea2013f275045d6bc3c1f860fd9c03b2957))
* **node:** enforce 9.6 KB inline budget and 3+ batch smart-folding ([a6bcc67](https://github.com/HungNguyenThac/rem-graph/commit/a6bcc677b3dd6067a3f171d24472ff3040e7743a))
* **resolve,watch:** resolve Rust cross-crate paths, pub use re-exports, and turbofish ([5f36ded](https://github.com/HungNguyenThac/rem-graph/commit/5f36ded8642efb4eef5d2405b9b42cbda27d1b00))


### Bug Fixes

* **installer,docs:** clarify global-only skip messages, expand opt-in skill tests, and sync docs ([5056c88](https://github.com/HungNguyenThac/rem-graph/commit/5056c888aa228f48cdd25315534a1bd74dba82a4))


### Performance Improvements

* **core,store,watch:** batch file hash lookups, reuse hash buffer, and add canonical RwLock watch health ([cd1da28](https://github.com/HungNguyenThac/rem-graph/commit/cd1da280334975dbef2190189d5905b57b31f134))


### Miscellaneous Chores

* **release:** prepare v1.0.0 release series ([41a2239](https://github.com/HungNguyenThac/rem-graph/commit/41a2239cbc790702f736022669ff899c1a0b62ff))
