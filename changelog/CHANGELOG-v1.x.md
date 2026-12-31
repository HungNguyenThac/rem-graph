# Changelog

## [1.3.0](https://github.com/HungNguyenThac/rem-graph/compare/v1.2.1...v1.3.0) (2026-12-31)


### Features

* **semantic:** answer the question asked and reserve a result for the declared definition ([abe75ae](https://github.com/HungNguyenThac/rem-graph/commit/abe75ae514132d7151117d84f58c5329b24679db))
* **semantic:** reserve last slot for term definition and respect qualified names ([b44a871](https://github.com/HungNguyenThac/rem-graph/commit/b44a8714907d47b382b1cd2fae04631f40731308))


### Bug Fixes

* **semantic:** find definitions whose own name holds a dot ([c89dfec](https://github.com/HungNguyenThac/rem-graph/commit/c89dfecc734bddec07d82917b57581e4dda76c2b))
* **terms:** validate the table cache by its text ([693e34c](https://github.com/HungNguyenThac/rem-graph/commit/693e34cee978a8488492e311549f43cc55152167))


### Performance Improvements

* **declarations:** use NodePlace projection for health and terms check ([524c4cc](https://github.com/HungNguyenThac/rem-graph/commit/524c4cc2f3d5eb08125c15a2972ea3cd80ca4538))
* **semantic:** use bounded top-k selection, galloping postings, and hoisted BM25 IDF ([c60ad28](https://github.com/HungNguyenThac/rem-graph/commit/c60ad2870040a8a8e6a8d829f593ad60459b80ec))
* **terms:** add stat-validated table cache and fast-path phrase matching ([030c383](https://github.com/HungNguyenThac/rem-graph/commit/030c3833105836425c9c0bea35d27793537958c8))

## [1.2.1](https://github.com/HungNguyenThac/rem-graph/compare/v1.2.0...v1.2.1) (2026-12-29)


### Bug Fixes

* **daemon:** bound a CLI tool call on every platform ([a31650e](https://github.com/HungNguyenThac/rem-graph/commit/a31650ef74c69b5640fe5ce8ce2998d139864aca))
* **daemon:** bound a CLI tool call on every platform ([7326fe7](https://github.com/HungNguyenThac/rem-graph/commit/7326fe7d17c44d20393b53d84002e222f067e5a3))
* **daemon:** release the caller's output pipes on Windows ([08b624e](https://github.com/HungNguyenThac/rem-graph/commit/08b624e5ab9ad39c57b93f773801219f6970c889))
* **daemon:** stop holding the caller's output pipes on Windows ([ef2ba98](https://github.com/HungNguyenThac/rem-graph/commit/ef2ba983865ab16d1e1a47c254b3fce4ba528cf5))

## [1.2.0](https://github.com/HungNguyenThac/rem-graph/compare/v1.1.0...v1.2.0) (2026-12-25)


### Features

* **core:** allow optional flow discovery without masking directory errors ([3519f64](https://github.com/HungNguyenThac/rem-graph/commit/3519f64c1951932eb543c2138e5f9a578fb0f12b))
* **embed:** offer Blink as an optional embedding model ([c60a420](https://github.com/HungNguyenThac/rem-graph/commit/c60a4207d7ce35bef251547902ea575320dd3bc8))
* **hooks:** advise on Claude Code and Codex instead of denying lookups ([b5dc726](https://github.com/HungNguyenThac/rem-graph/commit/b5dc726a07e551c1b3578f1ac263ebeba552eb0f))
* **hooks:** make both lookup guards follow the MCP strategy ([d284688](https://github.com/HungNguyenThac/rem-graph/commit/d284688f5654ecf7fb40ef2d80d9363de48b422f))
* **mcp:** distinguish caller declarations, sample edges and shown file counts ([1a2c748](https://github.com/HungNguyenThac/rem-graph/commit/1a2c7482058b5cd4d4a2cb241b7db3eefebd4b56))
* **mcp:** reuse declared flow ranking in Explore ([fbfd514](https://github.com/HungNguyenThac/rem-graph/commit/fbfd514ef8e902affe96f3232511e2ddf9adfa50))
* **mcp:** route indexed questions by intent and listed tools ([6b51930](https://github.com/HungNguyenThac/rem-graph/commit/6b51930739718935419042402c3e4eeb9678b32a))
* **mcp:** teach strategy, not only routing, in the instructions ([57bfe3f](https://github.com/HungNguyenThac/rem-graph/commit/57bfe3f7c1efbfda7eb5c61870af1fb481b74122))
* **node:** return a batch of symbols whole when it fits 24 KB ([9c566e1](https://github.com/HungNguyenThac/rem-graph/commit/9c566e15c3aa114e4e02934818f0700a45b9d512))
* strategy-led MCP guidance, advisory guard hooks, 24 KB batch reads, optional Blink model ([eaac5d5](https://github.com/HungNguyenThac/rem-graph/commit/eaac5d534478c481321c7a03996b87616ddbc33a))


### Bug Fixes

* **core:** report a flows or terms path below a file on Windows ([27ea813](https://github.com/HungNguyenThac/rem-graph/commit/27ea8136ac56c11edf91611a58be4b6975977622))
* **hooks:** close lookup guard gaps and correct its suggestions ([43922f9](https://github.com/HungNguyenThac/rem-graph/commit/43922f93992c7089bc2c3bf6e62b9cf51b49234c))
* **hooks:** keep backslashes a double-quoted shell word does not escape ([e361058](https://github.com/HungNguyenThac/rem-graph/commit/e3610581c0bda7393f772f82fb550008c4813527))
* **mcp:** align follow-up guidance with session tools and test intent routing ([cc7a379](https://github.com/HungNguyenThac/rem-graph/commit/cc7a379727b810fcc0b570d8bcacce6ae7b07b07))
* **mcp:** cap ambiguous flow resolution at three while preserving match counts ([57727b4](https://github.com/HungNguyenThac/rem-graph/commit/57727b4eedcfd9d7e5bb44fb4f2dd3121f694c9b))
* **mcp:** count only caller rows that fit the output byte budget ([5f9210e](https://github.com/HungNguyenThac/rem-graph/commit/5f9210e12c83e5d9b520c368de012a827fa47328))
* **mcp:** distinguish absent flows from unreadable declarations and scope source hints ([8b58213](https://github.com/HungNguyenThac/rem-graph/commit/8b5821357ecbaa75462164b1dc6d4e457ca8130a))
* **mcp:** distinguish declared flow order from indexed call edges in outlines ([af3124f](https://github.com/HungNguyenThac/rem-graph/commit/af3124fb2c6ab53b9d4e1d9a2938fdf4530c04ef))
* **mcp:** keep follow-up hints scoped to each session ([5f24284](https://github.com/HungNguyenThac/rem-graph/commit/5f242843e555876efa792a2fbccd3d0054c92787))
* **mcp:** name a flow by adjacent words in text with diacritics ([bb6af39](https://github.com/HungNguyenThac/rem-graph/commit/bb6af398733e3d903c7a35ecbde2c24af4310127))
* **mcp:** open explore only with flows the question names ([1d53638](https://github.com/HungNguyenThac/rem-graph/commit/1d53638a5560ee1c3f4e54e4457304d267382963))
* **mcp:** preserve batch read guidance only when node is listed ([a605bfb](https://github.com/HungNguyenThac/rem-graph/commit/a605bfbac213209043147bc30b0d5162d6ab6867))
* **mcp:** reserve exact elision bytes for ambiguous flow matches ([f52f725](https://github.com/HungNguyenThac/rem-graph/commit/f52f7257b6e04217781468df8070e281c2b34aa1))
* **mcp:** say in the explore description that it answers a question ([ca9fee2](https://github.com/HungNguyenThac/rem-graph/commit/ca9fee294cea43b20a04be491a7b8859dcc68186))
* **mcp:** send an unanswered flow lookup to explore ([9cdb53a](https://github.com/HungNguyenThac/rem-graph/commit/9cdb53a4ed0751a2f3602db0c9a2a4f67c599bdd))


### Performance Improvements

* **mcp:** parse only the requested flow on exact ID hits ([b8ca149](https://github.com/HungNguyenThac/rem-graph/commit/b8ca1490ffa23394a2db40c553ef9634216ff8ab))
* **mcp:** reuse matched flows when checking Explore phrase uniqueness ([8d67772](https://github.com/HungNguyenThac/rem-graph/commit/8d67772a4a670db1328bacb380e740c562fb72e1))
* **mcp:** shorten six tool descriptions and enforce a combined byte budget ([43476a3](https://github.com/HungNguyenThac/rem-graph/commit/43476a3315167a737352651c50a6f1f19d0b7e53))
* **mcp:** trim session instructions while retaining routing and recovery guidance ([9ca2684](https://github.com/HungNguyenThac/rem-graph/commit/9ca2684c580f547096e41b0b6e235d7facf0f6cf))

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
