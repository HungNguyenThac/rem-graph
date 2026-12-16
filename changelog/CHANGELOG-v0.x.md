# Changelog

## [0.65.0](https://github.com/HungNguyenThac/rem-graph/compare/v0.64.0...v0.65.0) (2026-12-16)


### Features

* **core:** add weighted multi-field Flows::filter with diacritic folding ([63974a0](https://github.com/HungNguyenThac/rem-graph/commit/63974a08d0142d5d0a2e19f06ed0c185b5a6020a))
* **explore,cli:** add directory prefix fast-path for rem_graph_explore ([1b47484](https://github.com/HungNguyenThac/rem-graph/commit/1b47484aafc6e280ffcb0772237a599cae73c4cd))
* **explore:** flip ExploreDefaultMode default to Skeleton with cross-transport parity tests (6c) ([65a3a54](https://github.com/HungNguyenThac/rem-graph/commit/65a3a54fd29f89a2fa4304997f3dfd1a9c46ffa8))
* **flows,mcp:** hide rem_graph_flow dynamically, pre-tokenize phrases, and cache schemas ([280ff23](https://github.com/HungNguyenThac/rem-graph/commit/280ff236cb43f1c01734bc1737ae134d9998aa65))
* **flows:** compress default list, add query filter, and batch step resolution ([0f252e0](https://github.com/HungNguyenThac/rem-graph/commit/0f252e0983490835a957153d353fc64faa3c14ff))
* **graph:** add Class#method normalization and shared B-Tree qualified lookup ([81abf8a](https://github.com/HungNguyenThac/rem-graph/commit/81abf8a12f207800af531307f527d75422463cae))
* **hooks,installer:** harden markdown head-probe guard, allow dir explore, and warn on legacy duplicate hooks ([817384f](https://github.com/HungNguyenThac/rem-graph/commit/817384ff9a7fbd175d7ea87204d688c4e00badca))
* **node,cli:** render ProvenFresh TypeAlias RHS, align includeCode=false, and add pin-first Class#method lookup ([247a351](https://github.com/HungNguyenThac/rem-graph/commit/247a3519869b7a3071506cb3a357c2508749f084))
* **search,graph,mcp:** add qualified B-Tree seek, batched traversal, and overload-safe Turn 1/2 queries ([f8ffb96](https://github.com/HungNguyenThac/rem-graph/commit/f8ffb965ddfc81e509246d594b03adb9a35c290d))
* **site:** add interactive EN/VI/ZH /benchmarks page and 3-round methodology ([46eeb85](https://github.com/HungNguyenThac/rem-graph/commit/46eeb85faa984a3a679f33dfb7bace00caa0898d))
* **site:** add interactive EN/VI/ZH /benchmarks page and homepage integration ([7ad7b1e](https://github.com/HungNguyenThac/rem-graph/commit/7ad7b1ea03e75d5c0f2215290f88f86c7a1c23e1))
* token efficiency across search, graph, flows, MCP, and hooks ([174a849](https://github.com/HungNguyenThac/rem-graph/commit/174a84939b53b1b402687c50c9037116c5499766))


### Bug Fixes

* **daemon,flows,mcp:** isolate daemon explore mode, tighten DSA hot paths, and close mutation gaps ([9795a7b](https://github.com/HungNguyenThac/rem-graph/commit/9795a7bbd494e992ab67f46820251314284d24eb))
* **explore,graph:** harden prompt-hook mode detection, caller batch sort, and test isolation ([adc0b58](https://github.com/HungNguyenThac/rem-graph/commit/adc0b58352bfaf2bc3c6b8470965a0c9ee82feb0))
* **explore:** fix rust cfg(test) char-literal lexer and make skeleton spans lazy ([193b7c0](https://github.com/HungNguyenThac/rem-graph/commit/193b7c0659b0ae97ecb7d5914aece9b922d3c8fb))
* **flows,mcp:** enforce published-index gate, encapsulate flow phrases, and bound flow probes ([4106126](https://github.com/HungNguyenThac/rem-graph/commit/4106126972f673b7ffbed46477450ed2fac2b68f))
* **hooks,docs,tests:** close dot-segment canonical bypass, fix mcp.md code span, and kill cursor/local-settings test gaps ([0820617](https://github.com/HungNguyenThac/rem-graph/commit/0820617296943cca2c7f67e98c7a89eb6982eed7))
* **mcp,explore:** harden file-view line precedence, drop redundant batch lookup, and diversify skeleton hints ([c18428f](https://github.com/HungNguyenThac/rem-graph/commit/c18428ff8c56aace9c35f61a89e378fbf9c00f7d))
* **mcp:** assert tool _meta parity, isolate schema budget test, and restore markdown/limit hints ([ea591af](https://github.com/HungNguyenThac/rem-graph/commit/ea591af7a92f02ca033eb71c87cef1c1e9eb3761))
* **mcp:** harden same-file overload hints, deterministic ordering, and batch dedup ([57402eb](https://github.com/HungNguyenThac/rem-graph/commit/57402ebe23f9a43f767e62cda9fdbfbf1903e52c))
* **mcp:** treat line as 1-based offset fallback in code file view ([ad0621e](https://github.com/HungNguyenThac/rem-graph/commit/ad0621e0d4ff0a65fc0d23d2dc40af7313afa72c))


### Performance Improvements

* **mcp:** compress instructions (&lt;=3KB) & 5-tool schema (&lt;=4.6KB) and refresh MCP goldens ([aaa0009](https://github.com/HungNguyenThac/rem-graph/commit/aaa000967b87ce5b0808ed45c81d99a8d9a921ec))
* **store,graph:** push down qualified context filter and harden fuzzy DP bounds ([313dd60](https://github.com/HungNguyenThac/rem-graph/commit/313dd60a40555ba355106f78dab15da93c8609c2))
* **store:** add 4-column node_places_by_names projection query ([7457255](https://github.com/HungNguyenThac/rem-graph/commit/7457255152d79ba3bf41b7139c02f9b798fc5693))
* **store:** add bounded pin-first file, keyed node, and scoped fuzzy queries ([79c7d83](https://github.com/HungNguyenThac/rem-graph/commit/79c7d839bc28b3ac8321093c384a34a6ad6a6c87))
* **store:** add covering-index file_paths_with_prefix and generated prefix queries ([f330945](https://github.com/HungNguyenThac/rem-graph/commit/f3309458fcfb27c6c1f14344be40ad8023be5404))

## [0.64.0](https://github.com/HungNguyenThac/rem-graph/compare/v0.63.1...v0.64.0) (2026-12-14)


### Features

* **site:** embed Cloudflare Web Analytics beacon in production builds ([4df4320](https://github.com/HungNguyenThac/rem-graph/commit/4df4320684484a66342883c3ae005fce41770d43))
* **site:** embed Cloudflare Web Analytics beacon in production builds ([d7e836a](https://github.com/HungNguyenThac/rem-graph/commit/d7e836aebc58315973b04d49bc0735612ac463ba))

## [0.63.1](https://github.com/HungNguyenThac/rem-graph/compare/v0.63.0...v0.63.1) (2026-12-14)


### Bug Fixes

* **ci:** isolate PROD_SITE_ORIGIN in publish-site and retry live production check ([20cbcb3](https://github.com/HungNguyenThac/rem-graph/commit/20cbcb30bcdf9f6ae11b3e9a0f3776451cf94795))
* **ci:** isolate PROD_SITE_ORIGIN in publish-site and retry live production check ([fe0dc4a](https://github.com/HungNguyenThac/rem-graph/commit/fe0dc4acafe9d04e0ca1f688e317705535b987bf))

## [0.63.0](https://github.com/HungNguyenThac/rem-graph/compare/v0.62.0...v0.63.0) (2026-12-13)


### Features

* **assets:** replace legacy diagram WebPs with unified Emerald-to-Teal dual-theme SVGs ([058c792](https://github.com/HungNguyenThac/rem-graph/commit/058c792e145e02259236f04863635336bfb56a08))

## [0.62.0](https://github.com/HungNguyenThac/rem-graph/compare/v0.61.0...v0.62.0) (2026-12-13)


### Features

* **brand:** unify Emerald-to-Teal logo and add Viewer UI favicon ([d329b76](https://github.com/HungNguyenThac/rem-graph/commit/d329b767a3eb3158d6d492e161cf346c2f99939c))
* **site,ui,docs:** align Emerald brand, expand Viewer UI & /viewer page, reorder navbars, and sync docs ([04dc332](https://github.com/HungNguyenThac/rem-graph/commit/04dc33281d3e9022dc39fcde8167c43979fadb84))
* **site:** add Guard Hooks to homepage, fix deep-dive links, and polish docs UX ([08ade3b](https://github.com/HungNguyenThac/rem-graph/commit/08ade3b6d3852b955d9f476816ee56a0c38193c1))
* **site:** add missing feature links and reorder Marketing and Docs navbars ([a88496a](https://github.com/HungNguyenThac/rem-graph/commit/a88496a752f0ab72559c233cc047b757d121a9a0))
* **site:** expand /viewer with Flows, Terms, Layer-Lens and refine copy ([73000f8](https://github.com/HungNguyenThac/rem-graph/commit/73000f8e04cb6c833458e0824953bed120c034df))
* **ui:** align viewer Emerald theme, add Flows/Terms/Layer-Lens home cards, and separate Symbol empty view ([4b9b8c3](https://github.com/HungNguyenThac/rem-graph/commit/4b9b8c396ae995fe0257856eeea1640142f2293d))


### Bug Fixes

* **site:** restore carousel FlowDiagram specificity and align /viewer locale copy ([bf1ff85](https://github.com/HungNguyenThac/rem-graph/commit/bf1ff85dd8b77d8f683ae9f3cb038e82f57201ec))
* **site:** restore light-theme image switching in ScreenFigure ([d8485d2](https://github.com/HungNguyenThac/rem-graph/commit/d8485d217f20a3d140cddbbc5b8e5b66bc559657))
* **ui:** meet WCAG AA contrast on HomeView diagnostic subtitles ([c9e6508](https://github.com/HungNguyenThac/rem-graph/commit/c9e6508a3bf9974485b86689c4e181b56010cf31))

## [0.61.0](https://github.com/HungNguyenThac/rem-graph/compare/v0.60.0...v0.61.0) (2026-12-12)


### Features

* **site:** add Agent Guard Hooks pages, fix /engine SVG, sync AS-BUILT terms, and auto-link latest release ([6a1b6e7](https://github.com/HungNguyenThac/rem-graph/commit/6a1b6e702cccf88040702a08e4661cd224ac1dd7))
* **site:** serve edge-cached /api/latest-release.json from Cloudflare worker ([e097341](https://github.com/HungNguyenThac/rem-graph/commit/e097341cb5a676551e78fd5a56a204e6e1d7f709))
* **site:** trilingual RemGraph website, core feature guides, and Agent Guard Hooks ([9604faa](https://github.com/HungNguyenThac/rem-graph/commit/9604faa48924996a8601c1677a42583d83b03345))

## [0.60.0](https://github.com/HungNguyenThac/rem-graph/compare/v0.59.2...v0.60.0) (2026-12-12)


### Features

* **cli,daemon,mcp,hooks:** compact status fast path, bounded caches, daemon sync coordinator, and Markdown read guard ([7d925d7](https://github.com/HungNguyenThac/rem-graph/commit/7d925d7551125d3a58416cd8af582e4f65f0323e))
* **hooks,installer:** block direct unbounded Markdown reads in favor of rem-graph node ([d2cae59](https://github.com/HungNguyenThac/rem-graph/commit/d2cae59f3e6f5a8a6d32629c9402a4340aef686d))


### Bug Fixes

* **mcp,cli:** release shared index lease before status I/O, IPC, and cold semantic model load ([6043263](https://github.com/HungNguyenThac/rem-graph/commit/60432638a37531995dbb2f2dc321929c4f0fa29f))
* **store:** suppress long-reader warning for sync shared lease and add edge_count ([ca62264](https://github.com/HungNguyenThac/rem-graph/commit/ca6226461b660dd099b4201933070df9cfa93580))
* **watch:** release shared lease before pending scans with atomic two-phase reader and O(N+M) merge ([ffa8d82](https://github.com/HungNguyenThac/rem-graph/commit/ffa8d8225f36f57e10a5eb4b2cb7e8d00db6007d))


### Performance Improvements

* **cli,watch,store:** add compact fast path for rem-graph status ([bef6470](https://github.com/HungNguyenThac/rem-graph/commit/bef6470ba6e755b3e0b95260f5e6a3b399a268bf))

## [0.59.2](https://github.com/HungNguyenThac/rem-graph/compare/v0.59.1...v0.59.2) (2026-12-11)


### Bug Fixes

* **daemon,mcp,cli:** coalesce daemon sync, serve base mmap vector segments, and bound multi-repo caches ([500b86c](https://github.com/HungNguyenThac/rem-graph/commit/500b86ca7a46ace051b19b7e7adc1a0a7801a19d))
* **daemon:** fix Windows-only clippy warnings in sync_control and session ([4b035e0](https://github.com/HungNguyenThac/rem-graph/commit/4b035e001cb2f5e73b6a024ee4cc0fc6817c1327))
* **mcp:** bound SingleFlight retry loops in segment_cache ([5b301af](https://github.com/HungNguyenThac/rem-graph/commit/5b301aff8d8cbb4d8beccb02560e6bd6076d9c79))
* **mcp:** extract O(1) BoundedLruMap, drop evicted arcs outside locks, and close publish/invalidation races ([d54b8ac](https://github.com/HungNguyenThac/rem-graph/commit/d54b8ac6c3fc4beab22fddba9aba57fc3b14d88d))
* **store:** gate test-only SyncLock::acquire_waiting to cfg(all(test, unix)) ([ffda04e](https://github.com/HungNguyenThac/rem-graph/commit/ffda04ec80c8467f651e1c899926ee1c9f24d16c))

## [0.59.1](https://github.com/HungNguyenThac/rem-graph/compare/v0.59.0...v0.59.1) (2026-12-11)


### Bug Fixes

* **installer:** auto-detect Grok Build and machine-installed local targets ([0da5fdd](https://github.com/HungNguyenThac/rem-graph/commit/0da5fddd48821fe3732d70d1b85ae170a94636a0))
* **installer:** auto-detect Grok Build and machine-installed local targets ([08a43f9](https://github.com/HungNguyenThac/rem-graph/commit/08a43f940b27ae29ad77ceddf3f6856624f983f4))

## [0.59.0](https://github.com/HungNguyenThac/rem-graph/compare/v0.58.0...v0.59.0) (2026-12-11)


### Features

* **cli:** make rem-graph status print compact OK by default ([78a3ac2](https://github.com/HungNguyenThac/rem-graph/commit/78a3ac275e01b93b43631e855713568419c5d398))
* **installer:** install hooks by default and compact status output ([da2ee8b](https://github.com/HungNguyenThac/rem-graph/commit/da2ee8b2cc9de9c2df28c4e2158d723e5b4f9a4b))
* **installer:** install search, read, and ponytail hooks by default ([02ed1fd](https://github.com/HungNguyenThac/rem-graph/commit/02ed1fd5103c18ac4ac07d72f64b6f8e45bff64c))


### Bug Fixes

* **cli:** surface oversized WAL warning in compact status output ([ab29863](https://github.com/HungNguyenThac/rem-graph/commit/ab29863fb4e42b4cc49bbd2fa63031e071534c1f))

## [0.58.0](https://github.com/HungNguyenThac/rem-graph/compare/v0.57.0...v0.58.0) (2026-12-10)


### Features

* **claude:** add indexed search guard and refine agent skill ([62b2ef3](https://github.com/HungNguyenThac/rem-graph/commit/62b2ef367c82bd18680ae50f77dcf3b474953ec3))
* **claude:** add project-aware read and search guards and update agent guidance ([b60cc4e](https://github.com/HungNguyenThac/rem-graph/commit/b60cc4ebe66e492349556429078efd16e1a8e5fb))
* **claude:** distribute an opt-in large Read guard as a plugin ([98c9cf7](https://github.com/HungNguyenThac/rem-graph/commit/98c9cf7906cb50e5c9c27ce5e16f60089187c826))


### Bug Fixes

* **claude:** resolve PR checks for read guard ([08e9df2](https://github.com/HungNguyenThac/rem-graph/commit/08e9df2b9287a1e25867207c927678ccfb4f7d77))

## [0.57.0](https://github.com/HungNguyenThac/rem-graph/compare/v0.56.0...v0.57.0) (2026-12-09)


### Features

* **cli:** read Markdown outlines and sections with rem-graph node ([da5875a](https://github.com/HungNguyenThac/rem-graph/commit/da5875af41dc58be43ab487cdb33144948fa5e26))
* **explore:** add [explore] default_mode config, skeleton mode, and maxChars ([dfc9450](https://github.com/HungNguyenThac/rem-graph/commit/dfc9450705f475cbfc371108fb9082dcf7f9eacf))
* **explore:** add CLI skeleton flags and tighten MCP tool definitions ([50d195e](https://github.com/HungNguyenThac/rem-graph/commit/50d195e4c201e36d87cb54d808a798d96637bfc2))
* **extract:** add document_admission and path normalization for Markdown ([846cce3](https://github.com/HungNguyenThac/rem-graph/commit/846cce3a27167838b39dd17da5791eb954d926ac))
* **extract:** add Markdown outline parser with tree-sitter-md ([5b44a36](https://github.com/HungNguyenThac/rem-graph/commit/5b44a3697417b68dc93b50404a0e56bd24affaf6))
* **extract:** resolve Markdown headings by name or section number ([f76b03b](https://github.com/HungNguyenThac/rem-graph/commit/f76b03b2200642f9fb3bf4eb8d9ff9c1448d1cd3))
* **flows:** add an outline view to rem_graph_flow and flows show ([914bb9e](https://github.com/HungNguyenThac/rem-graph/commit/914bb9e822971f57a8e2b15a55a56ca63a9b53aa))
* **mcp:** add Markdown file mode with outline and slices in rem_graph_node ([13a9ba5](https://github.com/HungNguyenThac/rem-graph/commit/13a9ba54125b1ef0e23cfd64a99b0fc81f33682f))
* **mcp:** advertise Markdown reads in the node schema and instructions ([aba5c56](https://github.com/HungNguyenThac/rem-graph/commit/aba5c56be5b7ca0dcc580c808433ffc5f25d789e))
* **mcp:** list only visible tools in server instructions ([9a9def5](https://github.com/HungNguyenThac/rem-graph/commit/9a9def5118ab4f77cbd14b442e4f0b2cdf9f3be2))
* **mcp:** read Markdown sections by heading in rem_graph_node ([39b29f0](https://github.com/HungNguyenThac/rem-graph/commit/39b29f058d74ca1ceadc839d1413d26d2296e284))
* **mcp:** route agents to the narrowest tool first ([81fcc1b](https://github.com/HungNguyenThac/rem-graph/commit/81fcc1b3f4539c72c76b4aecb7606ff6297c7b26))
* **node:** batch symbol lookup, compact trails, and large-file symbol map ([bc8c8d8](https://github.com/HungNguyenThac/rem-graph/commit/bc8c8d8843e07af10c4922192e90cbb644c03e11))
* **node:** clamp explicit file slices to [node] max_slice_lines ([09e263c](https://github.com/HungNguyenThac/rem-graph/commit/09e263c7f6064cddadeeb15943e5c3f7f93a0b09))
* **node:** compact large file symbol maps and later-page headers ([097782c](https://github.com/HungNguyenThac/rem-graph/commit/097782c95f7b68c921005a9d8e3b601ff4d1a090))
* **node:** default source maps to compact callable declarations ([d2ded14](https://github.com/HungNguyenThac/rem-graph/commit/d2ded144f48fea088bf2d2d582b9eaecd693ee72))
* **node:** read Markdown outlines and sections through CLI and MCP ([1b55233](https://github.com/HungNguyenThac/rem-graph/commit/1b55233f3712b25ad4bc009abc29535c7b796c01))
* **skill:** install reference guides alongside SKILL.md ([bb5f544](https://github.com/HungNguyenThac/rem-graph/commit/bb5f544c8132b82e9ff9771906eb1f3a3b0d857f))
* **terms:** match plurals, -ing/-ed forms and articles in phrases ([68419d6](https://github.com/HungNguyenThac/rem-graph/commit/68419d68e247d3328032229e2fb23eb9377a9df7))


### Bug Fixes

* **cli:** let a skeleton-default project ask explore for source ([825f2d5](https://github.com/HungNguyenThac/rem-graph/commit/825f2d57556a8a4627669b7ff013bb40bf3943da))
* **cli:** route node targets through one file-or-symbol rule ([540d170](https://github.com/HungNguyenThac/rem-graph/commit/540d1705f464a7bbbb14e3c538bbff7465d0b6a1))
* **daemon:** let a running sync finish before idle exit and report long syncs ([a0bfb9d](https://github.com/HungNguyenThac/rem-graph/commit/a0bfb9d5399ac03309839da2c4369eb32427b62b))
* **deps:** update serde_json to 1.0.157 for RUSTSEC-2026-0649, -0650 and -0659 ([5d2b254](https://github.com/HungNguyenThac/rem-graph/commit/5d2b254f076a29c732d714d4a006fb93a9e7c9df))
* **explore:** keep skeleton answers current and within maxChars ([9b84177](https://github.com/HungNguyenThac/rem-graph/commit/9b841775bcc3fb975db29a365dcaf09829ffec0d))
* **extract:** reject rooted Windows paths before document lookup ([63afa59](https://github.com/HungNguyenThac/rem-graph/commit/63afa59009bf695b4f75e25abf94da651d06790d))
* **extract:** reject rooted Windows paths before document lookup ([669eb5e](https://github.com/HungNguyenThac/rem-graph/commit/669eb5e4b6c6b25b0135a2832b84f9b62b2259a5))
* **mcp:** announce restricted tool lists and keep flow hints valid without rem_graph_flow ([cee6ab4](https://github.com/HungNguyenThac/rem-graph/commit/cee6ab48572df2d39ebbdd6c7411fcf53e41f786))
* **mcp:** give refused Markdown reads a next step and pin the contract ([2c8e21e](https://github.com/HungNguyenThac/rem-graph/commit/2c8e21e21e9df4d8bed794eb9f2cc19d97b4ebd1))
* **mcp:** keep Markdown section reads complete and non-repeating ([5cbde97](https://github.com/HungNguyenThac/rem-graph/commit/5cbde973d1d3e46ef79926730c636ae94f004657))
* **node:** bound cut slices by bytes and offer only readable names ([4c55440](https://github.com/HungNguyenThac/rem-graph/commit/4c554402a4cb9985f890ad8705818538e40c876c))
* **node:** pin the folded-member hint to its file and bound map size ([7eecbe2](https://github.com/HungNguyenThac/rem-graph/commit/7eecbe25a738322cfe316ca6fc3b8d5c9acfb167))
* **store:** join the sync transaction instead of a savepoint per store write ([5f6f4cc](https://github.com/HungNguyenThac/rem-graph/commit/5f6f4cc47685d6ee49d7fb1bd9008c268770ff02))


### Performance Improvements

* **mcp:** ask the store which indexed paths a file argument names ([e562209](https://github.com/HungNguyenThac/rem-graph/commit/e56220956fba1e3b26a853c4aa6d51d8e42bf8a6))

## [0.56.0](https://github.com/HungNguyenThac/rem-graph/compare/v0.55.2...v0.56.0) (2026-12-06)


### ⚠ BREAKING CHANGES

* `status --json` drops `layerDirty` and `layers --json` drops `midSync`; both were always `false` once syncs became one transaction.
* **store:** an index built by an earlier version is rebuilt on its next sync.
* crate and package names change, and an existing .semgraph/codegraph.db is no longer read; re-run `semgraph init`.

### Features

* **bench:** compare one layer of a layered store with --graph-diff db@layer ([bfd48ae](https://github.com/HungNguyenThac/rem-graph/commit/bfd48ae6a3d151fc0d08fd6baa960027e6c9e7b1))
* **cli:** add a terms guide and say when to update terms and flows ([2e6c611](https://github.com/HungNguyenThac/rem-graph/commit/2e6c611cbfcd7a1b0143dc0c56325be271c47fa3))
* **cli:** add init --parent and init --drop-layers ([b950ac5](https://github.com/HungNguyenThac/rem-graph/commit/b950ac5b737e6a56314f0f3e4612ab95d4eab9b0))
* **cli:** answer explore and the prompt hook from the shared daemon ([7f53c64](https://github.com/HungNguyenThac/rem-graph/commit/7f53c6495ed31b41b19ee9be540444aad26c0107))
* **cli:** distinguish declared flow steps from observed evidence ([79bd250](https://github.com/HungNguyenThac/rem-graph/commit/79bd2507b31aaa0020aa57cb528afeac71858c68))
* **cli:** draft, import and explain flow declarations ([3e23c61](https://github.com/HungNguyenThac/rem-graph/commit/3e23c610965c8299e511d28aaa558d83e725775c))
* **cli:** hidden probe command for the G0 benchmark (T6) ([bbc0547](https://github.com/HungNguyenThac/rem-graph/commit/bbc0547bf049defa7d0a671efd73de146d0b9c60))
* **cli:** list, show and check declared flows ([d02bebc](https://github.com/HungNguyenThac/rem-graph/commit/d02bebc776968f7eb171b4f4f4959e0dc1da31e1))
* **cli:** remove a layer, list the layers, and prune deleted branches ([3707e5b](https://github.com/HungNguyenThac/rem-graph/commit/3707e5ba32b77bace03e966bdee30cc003107b0d))
* **cli:** report the flows the changed files take part in ([800bec9](https://github.com/HungNguyenThac/rem-graph/commit/800bec9b761d8fddc3972a394dc3a3465c6f1e14))
* **core:** apply only the longest of overlapping query terms ([ae49791](https://github.com/HungNguyenThac/rem-graph/commit/ae49791fa174b4ad67cff02741e1a1a4a4a45882))
* **core:** read a project's declared business flows ([4500022](https://github.com/HungNguyenThac/rem-graph/commit/45000229573c41950ea28914b93c05cd5467959d))
* **core:** read a project's query terms table and match its phrases ([b0533ff](https://github.com/HungNguyenThac/rem-graph/commit/b0533ffb8bc293e1983f6bf342edbf6eda6781a3))
* **daemon:** answer a worktree only from its region's daemon ([27945a8](https://github.com/HungNguyenThac/rem-graph/commit/27945a8e2ae4e2b788c2437b46bce5b6010a8499))
* **daemon:** keep each worktree with a client live, and take sync turns ([dca76fa](https://github.com/HungNguyenThac/rem-graph/commit/dca76fa9c22c0ed99015ec0a3dde5f86bc9d6a82))
* **daemon:** one daemon home for each region of a store ([536253c](https://github.com/HungNguyenThac/rem-graph/commit/536253c9a48beab609ca8f43c2a304f1fff03d56))
* **daemon:** report a region daemon's live worktrees and sync queue, and free vectors before a memory restart ([7e328a9](https://github.com/HungNguyenThac/rem-graph/commit/7e328a91f612a6add565b2ed2b01595396dc858d))
* **embed:** encode text identically to Python model2vec ([b874e6b](https://github.com/HungNguyenThac/rem-graph/commit/b874e6be522f2a353b038ead61b1f7a9f9e1929d))
* **embed:** load and validate the potion-code-16M-v2 static model ([1ca775b](https://github.com/HungNguyenThac/rem-graph/commit/1ca775bdf42bc1ba6acd2ddd3e672062830c6ee3))
* **embed:** port Semble's BM25 tokenizer, path enrichment and scoring ([991d581](https://github.com/HungNguyenThac/rem-graph/commit/991d581e98ba479399a112be808cad33f9881def))
* **embed:** port Semble's hybrid ranking ([8c52d2e](https://github.com/HungNguyenThac/rem-graph/commit/8c52d2eff34f7c867491f9e8942d65cc99975acd))
* **embed:** port Semble's tree-sitter and line chunker ([4ecba9c](https://github.com/HungNguyenThac/rem-graph/commit/4ecba9c5ef0933c90bb13fa66479aef72847efd5))
* **embed:** write, map and check a shared vector segment ([50dcec5](https://github.com/HungNguyenThac/rem-graph/commit/50dcec5083cc7579d45f936c9beb2b1ad87d8edd))
* **explore:** seed natural-language queries from semantic search ([0b83d10](https://github.com/HungNguyenThac/rem-graph/commit/0b83d10e51d247ac9eb38111a076ceeb67a6aa22))
* **flows:** open explore with the flows a question names ([34e0b58](https://github.com/HungNguyenThac/rem-graph/commit/34e0b58dcf46b996329a8d553e7ae9b4fd7fc11b))
* **index:** run the semantic chunk pass after index and sync ([0184d17](https://github.com/HungNguyenThac/rem-graph/commit/0184d17236c7313f48c461d816e4469695b97ef6))
* **installer:** register as semgraph and only ever touch the current project ([25e4e62](https://github.com/HungNguyenThac/rem-graph/commit/25e4e6216c9783ae603f715cc962afaaf22bcca1))
* **install:** fetch the semantic search model after the binary ([c3dfe3d](https://github.com/HungNguyenThac/rem-graph/commit/c3dfe3dfde69c5a64e5eb4aa1e1090449cc55640))
* **mcp:** add the semgraph_flow tool ([ea09f7b](https://github.com/HungNguyenThac/rem-graph/commit/ea09f7b91cf6626696a81ec7fcbb0404d17c8068))
* **mcp:** apply query terms to semantic search and report what matched ([ac84ba3](https://github.com/HungNguyenThac/rem-graph/commit/ac84ba3cbc24483077b05967097428ced82a4e30))
* **mcp:** drop test and low-value files from explore at every size tier ([200a02e](https://github.com/HungNguyenThac/rem-graph/commit/200a02ee5e35e5dd6ac9ca514400e4ee18c4ddf4))
* **mcp:** have explore search for the names the query's terms stand for ([0b054e0](https://github.com/HungNguyenThac/rem-graph/commit/0b054e0abe761bf26280237ef6fddfcef5a6a974))
* **mcp:** list graph neighbors of a spelled name in semgraph_semantic ([bd6415d](https://github.com/HungNguyenThac/rem-graph/commit/bd6415d5dac9e977c70d0e4a51d491132cfd54a2))
* **mcp:** name the flows a node or impact answer takes part in ([946bb5c](https://github.com/HungNguyenThac/rem-graph/commit/946bb5c3d90ee37b844c0899101d17b7aff5fe75))
* **mcp:** suggest declared flows in explore and semantic answers ([a26ebd6](https://github.com/HungNguyenThac/rem-graph/commit/a26ebd6eb9ca2724806f000256decffe878edb31))
* **paths:** resolve a child layer's store through layer.json ([1d25211](https://github.com/HungNguyenThac/rem-graph/commit/1d25211f88675ea7386b039d14f6e18faddbc651))
* **prompt-hook:** suggest semgraph init for an unindexed project ([a6b6198](https://github.com/HungNguyenThac/rem-graph/commit/a6b61983b9ef648dedcc590c6e7fa860c4d5f6d8))
* **semantic:** let a process give back the vectors it holds ([add5c5d](https://github.com/HungNguyenThac/rem-graph/commit/add5c5d73dd5b694c8f2c8eae53d202b7a3d598b))
* **semantic:** match hyphenated codes exactly and report matched terms ([8d4382d](https://github.com/HungNguyenThac/rem-graph/commit/8d4382de05fa0b34462fee612f4a3980ddb00291))
* **semantic:** read a layered store's vectors from the shared root segment ([6e35aa8](https://github.com/HungNguyenThac/rem-graph/commit/6e35aa81b38ab46fdce504974c76309feab61ad4))
* **status:** report a layer's epoch, its pins and a dirty root ([5217449](https://github.com/HungNguyenThac/rem-graph/commit/5217449a6f97a45b8baea4f65930ec549c7d174d))
* **status:** report how a layered store's vectors are read ([9ca06f5](https://github.com/HungNguyenThac/rem-graph/commit/9ca06f5d29e6e34d97f409b1ade1936e7f7f7fb9))
* **status:** report semantic chunk coverage ([864136c](https://github.com/HungNguyenThac/rem-graph/commit/864136ce6f6b59b5442d4ea5caf5a49b0af9c81a))
* **store:** classify project_metadata keys for child layers ([e1d2677](https://github.com/HungNguyenThac/rem-graph/commit/e1d2677771317f7ef6ca5729ce520acffb52ad3b))
* **store:** keep the log's sidecars so a read-only reader can open the index ([8013ad0](https://github.com/HungNguyenThac/rem-graph/commit/8013ad0d9f34370cb4da8bd95fc2b15c843ddc24))
* **store:** key each child layer by the branch it is ([a298eb0](https://github.com/HungNguyenThac/rem-graph/commit/a298eb0b07b22f8b4e467622eac3ed750935831d))
* **store:** mark a sync's first write and reset a child to its pins ([58769fd](https://github.com/HungNguyenThac/rem-graph/commit/58769fd16da0a39205f463a22c58db1c6cf73325))
* **store:** name the daemon region a layer belongs to ([dc0eb75](https://github.com/HungNguyenThac/rem-graph/commit/dc0eb75bca0c2901d6ff6d41532410a7c46a5d7d))
* **store:** open each worktree as its own layer and create child layers ([891262a](https://github.com/HungNguyenThac/rem-graph/commit/891262a85e6148efbe2aa7b4471ff03dd8bfc960))
* **store:** read back fresh chunks and a chunk revision marker ([742e379](https://github.com/HungNguyenThac/rem-graph/commit/742e3799489da8fd6f30df698005be3c6f025e60))
* **store:** read searchable chunks on demand through a ChunkView ([3380f5d](https://github.com/HungNguyenThac/rem-graph/commit/3380f5d5fe257ea0f646c5dbb76ca56a98525e57))
* **store:** read the index at one SQLite WAL snapshot ([2ca772c](https://github.com/HungNguyenThac/rem-graph/commit/2ca772cf1b9a7a17b3a7c0925896f52e29c5fd6f))
* **store:** read the root's chunk rows, a layer's mask and its chain's rows ([8c17a19](https://github.com/HungNguyenThac/rem-graph/commit/8c17a19db018f2365b6760b4b5bdd9c243385a4d))
* **store:** record each child layer's worktree path ([d67422b](https://github.com/HungNguyenThac/rem-graph/commit/d67422beb8edce056470b5452ba623841e443664))
* **store:** report a shared index lease held long enough to hold up a writer ([94b271c](https://github.com/HungNguyenThac/rem-graph/commit/94b271c91dbb292d4bc9eaa27b3e6bd527b5d968))
* **store:** report a sync's checkpoint that readers held short ([ec31265](https://github.com/HungNguyenThac/rem-graph/commit/ec31265370c981e0f43152bb7360d7e145e5557a))
* **store:** store semantic chunks, vectors and BM25 postings per file ([18cd461](https://github.com/HungNguyenThac/rem-graph/commit/18cd4612df6f7b82091f53a0735fd25ec7da9c06))
* **store:** store the index as layers behind per-connection views ([1794dcd](https://github.com/HungNguyenThac/rem-graph/commit/1794dcd6190a3d7618b09277bb3506d867db00dc))
* **store:** version a sync's writes by epoch so a pinned layer can change ([4df12f7](https://github.com/HungNguyenThac/rem-graph/commit/4df12f77fdcad5badc39f4e3176f567fe28d30d6))
* **sync:** publish a sync without waiting for readers ([2c1a3af](https://github.com/HungNguyenThac/rem-graph/commit/2c1a3af85d173834dd801a844f53a435f8d62db2))
* **sync:** re-anchor a child layer on its parent and collect dead rows ([381349f](https://github.com/HungNguyenThac/rem-graph/commit/381349f4a3f4831d735f00dab506c7653a6b4bec))
* **sync:** remember a file's stat when its content hash matched ([87b5711](https://github.com/HungNguyenThac/rem-graph/commit/87b57113af0b8bcd55634f234098abdca57016d4))
* **sync:** run each incremental sync as one SQLite transaction ([56369ff](https://github.com/HungNguyenThac/rem-graph/commit/56369ff65c0588b7e1e4a0d6d02a0b4bb93444b8))
* **sync:** signal when re-anchoring is due, and re-anchor on it with reanchor = "auto" ([d244a9e](https://github.com/HungNguyenThac/rem-graph/commit/d244a9e9ecb5f1a6822b38be334f098f02073ae8))
* **sync:** sync a parent while its children pin it, and a root only when clean ([cb61436](https://github.com/HungNguyenThac/rem-graph/commit/cb6143679af03657fd1efe3c3f5b186ff6280428))
* **sync:** trace incremental sync phases and lock release ([5f9badc](https://github.com/HungNguyenThac/rem-graph/commit/5f9badc35f9ee351177c9ee3f20b8f3d0ba96975))
* **terms:** add terms check and report names the index lost ([ee326a0](https://github.com/HungNguyenThac/rem-graph/commit/ee326a018ac6c1c66c4b58cd74825a63db2cf959))
* **ui:** add flows, terms and layers screens with direct editing ([1ebee41](https://github.com/HungNguyenThac/rem-graph/commit/1ebee410469c12c530fae0ef58d02d79d5c43158))
* **watch:** add the semantic chunk pass ([0f2a136](https://github.com/HungNguyenThac/rem-graph/commit/0f2a136942a2a8c9beb020f1a3281cccb9d280f5))


### Bug Fixes

* **bench:** give A/B runs the semgraph env names and turn semantic search off ([5a4a205](https://github.com/HungNguyenThac/rem-graph/commit/5a4a205e62be39d9b53efde66ad06b9c5fe2593c))
* **bench:** skip posix_fadvise page-cache eviction on Apple targets ([a9f4307](https://github.com/HungNguyenThac/rem-graph/commit/a9f43070ead7f9d5aaf5007c16179f5ce144a532))
* bound reader temp caches and fence shared segment cleanup ([143cb9c](https://github.com/HungNguyenThac/rem-graph/commit/143cb9c11a5a2d13021cb49e714c9279c5159466))
* check caller files behind explore blast-radius claims ([2153f61](https://github.com/HungNguyenThac/rem-graph/commit/2153f618d61230d8e8756f4e2f76e88b762629e4))
* check drift for explore file pointers retained in the answer ([f33b62c](https://github.com/HungNguyenThac/rem-graph/commit/f33b62c287b43cddc85d507ad9c2011e339c5546))
* check indirect caller paths behind explore coverage claims ([5eb57be](https://github.com/HungNguyenThac/rem-graph/commit/5eb57beadcbb0efd3835c4beb0de0797d1f4a8a5))
* **ci:** make completion fixture and docs formatting portable ([e40d52b](https://github.com/HungNguyenThac/rem-graph/commit/e40d52b2de4ead1b409e551f32661abd48fe5699))
* **ci:** preserve Dart graph parity and use platform-native daemon streams ([d31e5ed](https://github.com/HungNguyenThac/rem-graph/commit/d31e5ed5cbf885e2af63fc21bc27c247818123f8))
* **cli:** distinguish changed candidates from confirmed flow paths ([4eccf7c](https://github.com/HungNguyenThac/rem-graph/commit/4eccf7ca62e70d221df47a24d9c238c41ba2bae2))
* **cli:** distinguish unknown flow impact from no hits ([530971f](https://github.com/HungNguyenThac/rem-graph/commit/530971ff7ab80d6871904d9f97113413f694a3ee))
* **cli:** harden term labels and output rendering ([d5e8fbf](https://github.com/HungNguyenThac/rem-graph/commit/d5e8fbff730f9e49a14f129d19821c4515588944))
* **core:** accept a config.toml without an [app] section ([a12e0c4](https://github.com/HungNguyenThac/rem-graph/commit/a12e0c44c45a976139c40d9b9db724ea6285ac2d))
* **core:** leave out only the query terms that clash, with a warning ([d0d071a](https://github.com/HungNguyenThac/rem-graph/commit/d0d071aa2cd883be5ae137a1e176bdf2a1b5d226))
* **core:** read the terms table from the same file that was checked ([c586026](https://github.com/HungNguyenThac/rem-graph/commit/c586026d8f8b9a1ecb3f2dbcacf19461accde75e))
* **core:** warn about unknown [terms] keys instead of dropping the table ([d66d990](https://github.com/HungNguyenThac/rem-graph/commit/d66d9900bbf08fd54bd17a8241754ac57cab9a1f))
* **daemon:** answer every MCP call when the shared daemon dies ([9840686](https://github.com/HungNguyenThac/rem-graph/commit/9840686acb51a6bc0c145929a8292f79553fb060))
* **daemon:** hand a worktree between region daemons and bind each daemon to one resolution ([acd7bdf](https://github.com/HungNguyenThac/rem-graph/commit/acd7bdf12f7ca688d1caf148cab21718c4accc2a))
* **deps:** upgrade SQLite, MCP and URL dependencies flagged by audit ([c9a2da9](https://github.com/HungNguyenThac/rem-graph/commit/c9a2da936b3a3c62af600f5e07f7ce1e9972b5ce))
* **docs:** resolve bilingual preview routes and format package manifest ([7a94ff4](https://github.com/HungNguyenThac/rem-graph/commit/7a94ff4c047082241ec2a837a40cc7f6ecfd1f8b))
* **embed:** fail closed on tensors and token flags the encoder ignores ([64cc77c](https://github.com/HungNguyenThac/rem-graph/commit/64cc77c9e1f94edd317bfc80904ee9393f975f38))
* **embed:** number chunk lines in linear time ([cb7b53a](https://github.com/HungNguyenThac/rem-graph/commit/cb7b53a7fd4b02dd9781de8739c63ac9fcb27182))
* **embed:** read a query's chunks once and drop candidates it cannot locate ([c1ad78a](https://github.com/HungNguyenThac/rem-graph/commit/c1ad78a1afd128494f1fc85b611ec6e6552d304c))
* **eval:** check the sem-graph arm's model and chunks through semgraph status ([53ca20f](https://github.com/HungNguyenThac/rem-graph/commit/53ca20fbc4f21fb69c83ceb417f86b64b05a74a4))
* **eval:** detect a live writer through writer.json, not writer.pid ([617a5e0](https://github.com/HungNguyenThac/rem-graph/commit/617a5e0b3839375971ee6f4e26c0becbcaceedfa))
* **eval:** give the real-claude probe its arm instructions ([c05c832](https://github.com/HungNguyenThac/rem-graph/commit/c05c83225da2de3443f5146779ce38365ccf491e))
* **eval:** parse the Rust explore section header ([5b4a372](https://github.com/HungNguyenThac/rem-graph/commit/5b4a3725e7a78d62b26efd2745183f260b5994c9))
* **eval:** summarize a G0 file that is empty or mixes runs ([5e82fa6](https://github.com/HungNguyenThac/rem-graph/commit/5e82fa65d5e486cfaa06194ae6c68da9131ec71a))
* **eval:** writer guard uses ps -p; FIFO check cannot hang ([8349da7](https://github.com/HungNguyenThac/rem-graph/commit/8349da7b07c6a28d5678f18fcc6d6aa6f2705971))
* exclude unverified source from semantic ranking and explore seeds ([b77cba0](https://github.com/HungNguyenThac/rem-graph/commit/b77cba08b386979c7f07f49f262f8a3413854331))
* explain project-relative glob filters in MCP file listings ([633b2a9](https://github.com/HungNguyenThac/rem-graph/commit/633b2a9feeef61c1bf095edb0d55e07f761884cd))
* **explore:** cap exact-name roots and truncate the routing log query ([2740817](https://github.com/HungNguyenThac/rem-graph/commit/2740817f35a71004d28e6082f808f0433eee13b8))
* **installer,watch:** never match or remove upstream CodeGraph's hooks and entries ([4cac157](https://github.com/HungNguyenThac/rem-graph/commit/4cac15707e5747a04d332d1f1bac3a85ee05a36e))
* keep prompt text out of routing logs ([16e50e8](https://github.com/HungNguyenThac/rem-graph/commit/16e50e867eb26625d1891b9597cf5d5ed7ac0915))
* keep the no-index prompt hook silent and skip semantic warm-up when off ([f9a8e37](https://github.com/HungNguyenThac/rem-graph/commit/f9a8e370ad82386656044e0bab7794d7accf4ed4))
* **layers:** check a layer's sessions under the exclusive lease and fail closed on an unknown answer ([d312bd5](https://github.com/HungNguyenThac/rem-graph/commit/d312bd5557f71f40d70a2246dff380e85e2b01a3))
* **layers:** keep a layer a session uses from removal ([a6cec9e](https://github.com/HungNguyenThac/rem-graph/commit/a6cec9e3cc69e2ff5f702a39b3c83cad4018b46d))
* **layers:** settle the review of re-anchoring and layer removal ([2a894ca](https://github.com/HungNguyenThac/rem-graph/commit/2a894ca3f7e041d74b380a8d5cad577e2c370351))
* **mcp:** close the gaps a review found in query terms ([1bba731](https://github.com/HungNguyenThac/rem-graph/commit/1bba731824cd630633d62c5c352799e8fe22f5d2))
* **mcp:** explain an empty explore by the words the user asked ([177b5f9](https://github.com/HungNguyenThac/rem-graph/commit/177b5f9642f38ebc026d0a1b92dadb76d79a97a2))
* **mcp:** give every located chunk a root before names and second symbols ([08134d9](https://github.com/HungNguyenThac/rem-graph/commit/08134d954ea94b501bd2dbd1dabae99722102d3a))
* **mcp:** give explore's room to the symbols and files the question reached ([e81973d](https://github.com/HungNguyenThac/rem-graph/commit/e81973d9696d4abb5609ed4343bbe22984ecf5ab))
* **mcp:** honor SEMGRAPH_SEMANTIC=0 in sessions served by a shared daemon ([89e5da9](https://github.com/HungNguyenThac/rem-graph/commit/89e5da9223c5c98fd200efa0a0a9efa620c27214))
* **mcp:** keep a flow step's signature on one line ([278327e](https://github.com/HungNguyenThac/rem-graph/commit/278327e0c806138bac22a6fe8704ec22138e5d92))
* **mcp:** keep a located file among explore's semantic roots ([8de19ce](https://github.com/HungNguyenThac/rem-graph/commit/8de19ce8a596de50d15b8ca1ae6c4051c630363f))
* **mcp:** seed only meaningful definitions, falling back to code scopes ([6988131](https://github.com/HungNguyenThac/rem-graph/commit/69881315594997cfb535e808eec82415ab333c89))
* **mcp:** verify file-only flow mentions per request ([45d6bce](https://github.com/HungNguyenThac/rem-graph/commit/45d6bcec7fa33e6071deb5a2488e9974ac480191))
* refuse drifted explore source during watcher recovery ([1c4aa45](https://github.com/HungNguyenThac/rem-graph/commit/1c4aa45202a152049b81c85dc5580d57938a7b11))
* report conflicting term groups ([416f419](https://github.com/HungNguyenThac/rem-graph/commit/416f41962b1e6a0ca96e4b84f94600179bb693fa))
* **semantic:** embed chunks as Semble does and pick up a late model ([75de585](https://github.com/HungNguyenThac/rem-graph/commit/75de585c22096fca9ffcfdc43f7bb26a4226319c))
* **semantic:** keep held chunks to their layer and move views to the current segment ([22bcbc5](https://github.com/HungNguyenThac/rem-graph/commit/22bcbc58440cc306ec03b53257d57ad4dca65efe))
* **serve:** honor no-watch for catch-up sync ([892acf6](https://github.com/HungNguyenThac/rem-graph/commit/892acf6f1ef206194d695744407fa1019774b880))
* **store:** begin every write transaction IMMEDIATE ([61d8f4c](https://github.com/HungNguyenThac/rem-graph/commit/61d8f4cca96b38bcd9339a3dbcd45559478afa22))
* **store:** bring back the rows a pinned layer's sync rewrites unchanged ([5769faf](https://github.com/HungNguyenThac/rem-graph/commit/5769fafadcdc9adb82d247b11756de2b92e12ba6))
* **store:** find the root rows born after a pin by the pin ([b4896e4](https://github.com/HungNguyenThac/rem-graph/commit/b4896e41c401c29435a5ad6bfb9bfde0aba5f983))
* **store:** keep a sync's lens to its own layer chain for rows written after it opened ([6d2f7fd](https://github.com/HungNguyenThac/rem-graph/commit/6d2f7fdf7d9945d38810671de2c95e3fc58ad6a7))
* **store:** keep lens views flat and complete the trigger emulation ([a6d6863](https://github.com/HungNguyenThac/rem-graph/commit/a6d6863b05f90c8135de1e619c69ab36d3074d9b))
* **store:** let a queued writer in before the next sync ([0bcea51](https://github.com/HungNguyenThac/rem-graph/commit/0bcea51e8b64e4a5f4cf2cbe9ac73e3593cda4f0))
* **store:** preserve canonical Windows drive paths in read-only SQLite URIs ([f2ad198](https://github.com/HungNguyenThac/rem-graph/commit/f2ad198b73f630d8af67ef36ac469dbd77813a73))
* **store:** queue a waiting writer ahead of new readers of an index ([d75f22f](https://github.com/HungNguyenThac/rem-graph/commit/d75f22f98ff1d8e2ddb5ea56f4ab6cc91553b4c7))
* **store:** read a Current index on demand instead of copying it into memory ([2c36939](https://github.com/HungNguyenThac/rem-graph/commit/2c36939fc8c4ac656c8f52ccb161f8aba3219369))
* **store:** read a hint through the log whenever one exists ([eafcedd](https://github.com/HungNguyenThac/rem-graph/commit/eafcedd88ad4655a23ae6850dc8c0f4360e102d4))
* **store:** read a store's child layers without leaving SQLite sidecars ([0871a43](https://github.com/HungNguyenThac/rem-graph/commit/0871a43069beb3347ff6bad9db425d9400bf8685))
* **store:** refuse to migrate a store a sync left mid-sync ([241015c](https://github.com/HungNguyenThac/rem-graph/commit/241015c7d522dea75c993bc92169c8a1c93458ce))
* **sync:** answer readers from the index before an incremental sync ([64ec0a2](https://github.com/HungNguyenThac/rem-graph/commit/64ec0a244d363bda8529adff897fb6ebcaf53bdf))
* **sync:** avoid WAL reads of a namespace that refuses sync ([485f775](https://github.com/HungNguyenThac/rem-graph/commit/485f7751cafb8d90cba41790e925dd6af1e17106))
* **sync:** fail a sync whose transaction SQLite rolled back ([fe43469](https://github.com/HungNguyenThac/rem-graph/commit/fe4346924b774a88449c9fb99511039d1725d002))
* **sync:** keep a module that exports nothing out of the surface ([ba74eee](https://github.com/HungNguyenThac/rem-graph/commit/ba74eee17e5771236115b63215f6d69d90e7e69b))
* **sync:** re-resolve importers when what resolution reads of a JS/TS declaration changes ([deb613f](https://github.com/HungNguyenThac/rem-graph/commit/deb613f5f5395d25e8a2f2110a7efcfb7363eb4a))
* **sync:** redo a sync that stopped after it wrote ([0236511](https://github.com/HungNguyenThac/rem-graph/commit/02365113aea235a58f8efcf5af1190c0a7756be2))
* **sync:** refuse a layer's path sync while git merges or rebases its branch ([5ec50a1](https://github.com/HungNguyenThac/rem-graph/commit/5ec50a1b5605b38b5bbec775e99aee9632002cf3))
* **sync:** serve reads from a dirty root and retry its paused catch-up ([7c27c8f](https://github.com/HungNguyenThac/rem-graph/commit/7c27c8fff2756aa23da87e8713c23de9bc1f28c7))
* **sync:** stop re-resolving every JS file when a file lands in a new folder ([671f767](https://github.com/HungNguyenThac/rem-graph/commit/671f7675c4cc2e8f7fb8eda312c54210639493b1))
* use the documented clashing_phrases status field ([579a5af](https://github.com/HungNguyenThac/rem-graph/commit/579a5af8a727b54fb61e3a8d2e735fd9b643de22))
* verify request-local source against the indexed content hash ([ca148ed](https://github.com/HungNguyenThac/rem-graph/commit/ca148edb460ca90107b10d060bab5b24537db606))
* **watch:** rebind external symlink targets on retarget ([7608efa](https://github.com/HungNguyenThac/rem-graph/commit/7608efa22012a1943fee44a92989952fab6050cf))
* **watch:** restart the debounce only for events that queue a path ([fed337a](https://github.com/HungNguyenThac/rem-graph/commit/fed337a82d926add128322d99c695576f33fa083))


### Performance Improvements

* cache sparse line offsets for repeated source spans ([d504642](https://github.com/HungNguyenThac/rem-graph/commit/d50464212ba0f735e9c4e4de4cf7de204b02e132))
* **cli:** batch observed flow edge checks ([d9ddb36](https://github.com/HungNguyenThac/rem-graph/commit/d9ddb363a0c699c9c589871a0f3f326016ebceab))
* **daemon:** load the semantic index before the first query ([52e74d8](https://github.com/HungNguyenThac/rem-graph/commit/52e74d831eaf9f82f3f2ddef9b5d0921af27490d))
* **daemon:** reload the chunk index after each watcher sync ([2cd28d5](https://github.com/HungNguyenThac/rem-graph/commit/2cd28d5c6ee12901a4adf0f8099df30e8df9daa7))
* **embed:** convert f16 to f32 by bit rebasing ([8df93f7](https://github.com/HungNguyenThac/rem-graph/commit/8df93f77c8c203abb69f1bf6ac6973186ba29b45))
* **embed:** memory-map the model so daemons share one copy ([cafe7f0](https://github.com/HungNguyenThac/rem-graph/commit/cafe7f01426a4ff8b2ee8b8fd3a60f42934c1ad9))
* **explore:** count only the files a query sizes its answer by ([1ca0d69](https://github.com/HungNguyenThac/rem-graph/commit/1ca0d6919c2b8d42c5ac21c53655298a5682fc19))
* **flows:** match a qualified name without allocating ([9410fea](https://github.com/HungNguyenThac/rem-graph/commit/9410fead8fefc023a84b356f6d1f78228c3ad220))
* **flows:** read the declared names in one pass ([239e465](https://github.com/HungNguyenThac/rem-graph/commit/239e4654e34f008eac622e079e05521e724678e9))
* **graph:** read only the names a prompt word can be a segment of ([2182c2b](https://github.com/HungNguyenThac/rem-graph/commit/2182c2b1d2b2769ff0ee80bb7f2946b64737ff35))
* **mcp:** bring held embeddings up to date from the chunks a sync wrote ([d54fad4](https://github.com/HungNguyenThac/rem-graph/commit/d54fad42eb31d02efea27da6fe0ab637e76defe2))
* **mcp:** read semantic chunks on demand instead of loading the index ([dc65279](https://github.com/HungNguyenThac/rem-graph/commit/dc65279413407ec3e8a02bc31dc5a3b286dd8def))
* **mcp:** read semantic postings from the term index while embeddings are shared ([d082b1a](https://github.com/HungNguyenThac/rem-graph/commit/d082b1a258973b6f887ce33102b7bdec62f8b357))
* **mcp:** send a cold-start session's tool calls to the daemon once it is up ([eb28074](https://github.com/HungNguyenThac/rem-graph/commit/eb28074af2fc18f75184d99510c9f3a7ce26fa64))
* **resolve:** ask the store per name before reading every symbol name ([b4e3e44](https://github.com/HungNguyenThac/rem-graph/commit/b4e3e44dddc4793ea3f241f2a6ab4bbc616f8afe))
* **resolve:** bound the node count an incremental resolve decides parallelism by ([6c0c49e](https://github.com/HungNguyenThac/rem-graph/commit/6c0c49ed31d7e046992eb4483c40ed6a83751c26))
* **resolve:** read a file's and a name's nodes without copying the list ([16ab528](https://github.com/HungNguyenThac/rem-graph/commit/16ab528bbb0ecb40987c07ff768144f708abd2c6))
* **resolve:** reuse regexes compiled from reference names ([fc7d588](https://github.com/HungNguyenThac/rem-graph/commit/fc7d5885e71c7061d9a82b988fb8c03a35d630d5))
* **resolve:** stop compiling declaration patterns for every name ([c996ed1](https://github.com/HungNguyenThac/rem-graph/commit/c996ed1a9675a8d5bb9386277a8a795be026e808))
* **semantic:** update the chunk index per file and fill seed slots deeper ([fe79eaa](https://github.com/HungNguyenThac/rem-graph/commit/fe79eaa1a785118bac8c327777a571dc29b14a24))
* **store:** keep the statements a sync repeats prepared ([c522ba5](https://github.com/HungNguyenThac/rem-graph/commit/c522ba552891abef15d83f7acf6b59ceff536118))
* **store:** record each file's chunk width beside its chunks ([1dc8064](https://github.com/HungNguyenThac/rem-graph/commit/1dc806431167d6774a6ab42ceb4a5cec41dac50d))
* **store:** retain matching parked references during dependent refresh ([c065525](https://github.com/HungNguyenThac/rem-graph/commit/c065525b766ea96c521a27729ea32f85ff5d1eac))
* **store:** seek a child layer's edge inserts by identity ([6e59bf8](https://github.com/HungNguyenThac/rem-graph/commit/6e59bf899aca9df72a9bbc0cf364f2bdd70bf83c))
* **store:** seek the parked references a sync retries by their retry keys ([b775452](https://github.com/HungNguyenThac/rem-graph/commit/b7754528e34244b6745a86120382ad0d3ae68f62))
* **sync:** keep a declaration-only change out of the modules that merely use it ([e877847](https://github.com/HungNguyenThac/rem-graph/commit/e87784780422c796ffeb6603855d889d4f1c9a76))
* **sync:** re-resolve only the dependents that write a moved declaration's name ([ae63d14](https://github.com/HungNguyenThac/rem-graph/commit/ae63d142cd025cbb04de5a36e03a74ae33ef1c77))
* **sync:** resolve refreshed references in memory ([e54d731](https://github.com/HungNguyenThac/rem-graph/commit/e54d7318cf1d760cf30c205e4b09cfa5aabd61de))
* **sync:** stop a moved JS or TS node from re-resolving its namesakes ([a43c877](https://github.com/HungNguyenThac/rem-graph/commit/a43c877fd52b780fd2235964804930def4ae730b))
* **sync:** stop following a moved name into the values made from it ([9b6a6ee](https://github.com/HungNguyenThac/rem-graph/commit/9b6a6ee65d4b65d8e5f30516d79d99d32ad42ddb))
* use indexed path ranges for lens-scoped MCP file listings ([c68b0e0](https://github.com/HungNguyenThac/rem-graph/commit/c68b0e0d8f5643eb8be2b239d408ae3ede15844b))
* **watch:** split a reader's lines once when refreshing Python global readers ([955b0e3](https://github.com/HungNguyenThac/rem-graph/commit/955b0e3f5220cffa7b5b01c7c84607924401b94c))


### Code Refactoring

* rename CodeGraph to semgraph throughout ([2b32389](https://github.com/HungNguyenThac/rem-graph/commit/2b323891963f0f2d5b2c947c1120df86a11d4b42))
* stop reporting a mid-sync layer to readers ([6d06db0](https://github.com/HungNguyenThac/rem-graph/commit/6d06db0e4d5c0b307820001817076bd4ffe5537e))

## [0.55.2](https://github.com/sunerpy/codegraph-rust/compare/v0.55.1...v0.55.2) (2026-10-22)


### Bug Fixes

* **cli:** status reports a current index under the uninit tombstone ([139fb0a](https://github.com/sunerpy/codegraph-rust/commit/139fb0a25453cf0ae7ecdd4b79029d5283d8b1b8))
* **store:** an older version's uninit stays uninitialized ([139fb0a](https://github.com/sunerpy/codegraph-rust/commit/139fb0a25453cf0ae7ecdd4b79029d5283d8b1b8))
* **store:** only an explicit init rebuilds under the uninit tombstone ([139fb0a](https://github.com/sunerpy/codegraph-rust/commit/139fb0a25453cf0ae7ecdd4b79029d5283d8b1b8))
* **store:** uninit removes an index an older version built ([139fb0a](https://github.com/sunerpy/codegraph-rust/commit/139fb0a25453cf0ae7ecdd4b79029d5283d8b1b8))

## [0.55.1](https://github.com/sunerpy/codegraph-rust/compare/v0.55.0...v0.55.1) (2026-10-22)


### Bug Fixes

* **daemon:** upgrade an outdated index before the daemon starts serving it ([#330](https://github.com/sunerpy/codegraph-rust/issues/330)) ([b6f0106](https://github.com/sunerpy/codegraph-rust/commit/b6f010665e8a9e6ef726a158882cf549099908a5))

## [0.55.0](https://github.com/sunerpy/codegraph-rust/compare/v0.54.0...v0.55.0) (2026-10-21)


### Features

* **cli:** report files needing reindex and files with parse errors ([0796c8a](https://github.com/sunerpy/codegraph-rust/commit/0796c8a4010fbb5d7f8d157244498b6f4d8ee2b6))
* **core:** detect minified scripts by content and keep their symbols file-local ([0796c8a](https://github.com/sunerpy/codegraph-rust/commit/0796c8a4010fbb5d7f8d157244498b6f4d8ee2b6))
* **extract:** C and C++ preParse round 2, brace-derived scopes and types in declarations ([0796c8a](https://github.com/sunerpy/codegraph-rust/commit/0796c8a4010fbb5d7f8d157244498b6f4d8ee2b6))
* **extract:** CFML container tags, cfinterface, cfscript-in-tag re-parse and cfquery ([0796c8a](https://github.com/sunerpy/codegraph-rust/commit/0796c8a4010fbb5d7f8d157244498b6f4d8ee2b6))
* **extract:** CommonJS requires import their files ([0796c8a](https://github.com/sunerpy/codegraph-rust/commit/0796c8a4010fbb5d7f8d157244498b6f4d8ee2b6))
* **extract:** emit instantiations for object creation and literal construction ([0796c8a](https://github.com/sunerpy/codegraph-rust/commit/0796c8a4010fbb5d7f8d157244498b6f4d8ee2b6))
* **extract:** fold Vue, Svelte and Astro scripts into the component's file node ([0796c8a](https://github.com/sunerpy/codegraph-rust/commit/0796c8a4010fbb5d7f8d157244498b6f4d8ee2b6))
* **extract:** Go type aliases, defined types and standalone doc comments ([0796c8a](https://github.com/sunerpy/codegraph-rust/commit/0796c8a4010fbb5d7f8d157244498b6f4d8ee2b6))
* **extract:** Kotlin infix calls, Lombok members, Java enum bodies and C# accessor bodies ([0796c8a](https://github.com/sunerpy/codegraph-rust/commit/0796c8a4010fbb5d7f8d157244498b6f4d8ee2b6))
* **extract:** parse Flow-marked files as TSX with Flow syntax blanked ([0796c8a](https://github.com/sunerpy/codegraph-rust/commit/0796c8a4010fbb5d7f8d157244498b6f4d8ee2b6))
* **extract:** record class heritage for C#, Python, PHP, Objective-C, Go and Dart ([0796c8a](https://github.com/sunerpy/codegraph-rust/commit/0796c8a4010fbb5d7f8d157244498b6f4d8ee2b6))
* **extract:** same-file value references and static member reads ([0796c8a](https://github.com/sunerpy/codegraph-rust/commit/0796c8a4010fbb5d7f8d157244498b6f4d8ee2b6))
* **extract:** type-annotation references for Rust, Go, Java, Kotlin, Scala, C#, Swift, Dart and PHP ([0796c8a](https://github.com/sunerpy/codegraph-rust/commit/0796c8a4010fbb5d7f8d157244498b6f4d8ee2b6))
* **resolve:** a call reaches the overload its arguments fit ([0796c8a](https://github.com/sunerpy/codegraph-rust/commit/0796c8a4010fbb5d7f8d157244498b6f4d8ee2b6))
* **resolve:** C++ alias receivers, base classes by name lookup and macro-opened namespaces ([0796c8a](https://github.com/sunerpy/codegraph-rust/commit/0796c8a4010fbb5d7f8d157244498b6f4d8ee2b6))
* **resolve:** Dart library visibility, import URIs, parts, getters, call chains and annotations ([0796c8a](https://github.com/sunerpy/codegraph-rust/commit/0796c8a4010fbb5d7f8d157244498b6f4d8ee2b6))
* **resolve:** JavaScript namespace re-exports, default aliases and destructured call results ([0796c8a](https://github.com/sunerpy/codegraph-rust/commit/0796c8a4010fbb5d7f8d157244498b6f4d8ee2b6))
* **resolve:** Python package re-exports, module members, pytest fixtures and Django managers ([0796c8a](https://github.com/sunerpy/codegraph-rust/commit/0796c8a4010fbb5d7f8d157244498b6f4d8ee2b6))
* **resolve:** Swift extensions and conformance, Go receiver types, Rust variant paths ([0796c8a](https://github.com/sunerpy/codegraph-rust/commit/0796c8a4010fbb5d7f8d157244498b6f4d8ee2b6))
* **ui:** Map collapses pass-through folders and opens on the whole repo ([0796c8a](https://github.com/sunerpy/codegraph-rust/commit/0796c8a4010fbb5d7f8d157244498b6f4d8ee2b6))


### Bug Fixes

* **daemon:** answer proxied initialize and tools/list as the direct server does ([0796c8a](https://github.com/sunerpy/codegraph-rust/commit/0796c8a4010fbb5d7f8d157244498b6f4d8ee2b6))
* **daemon:** replace a daemon left by an older install ([0796c8a](https://github.com/sunerpy/codegraph-rust/commit/0796c8a4010fbb5d7f8d157244498b6f4d8ee2b6))
* **dead-code:** unresolved decorators and lifecycle hooks count ([0796c8a](https://github.com/sunerpy/codegraph-rust/commit/0796c8a4010fbb5d7f8d157244498b6f4d8ee2b6))
* **deps:** update quinn-proto to 0.11.19, rustls to 0.23.46 and self_update to 1.3.1 ([0796c8a](https://github.com/sunerpy/codegraph-rust/commit/0796c8a4010fbb5d7f8d157244498b6f4d8ee2b6))
* **deps:** update rustls-webpki to 0.103.16 and webpki-roots to 1.0.10 ([0796c8a](https://github.com/sunerpy/codegraph-rust/commit/0796c8a4010fbb5d7f8d157244498b6f4d8ee2b6))
* **extract:** Shopify JSON is Liquid only inside a theme; references stay in their theme ([0796c8a](https://github.com/sunerpy/codegraph-rust/commit/0796c8a4010fbb5d7f8d157244498b6f4d8ee2b6))
* **extract:** stop indexing phantom macro functions ([0796c8a](https://github.com/sunerpy/codegraph-rust/commit/0796c8a4010fbb5d7f8d157244498b6f4d8ee2b6))
* **extract:** store the sniffed language on the file row ([0796c8a](https://github.com/sunerpy/codegraph-rust/commit/0796c8a4010fbb5d7f8d157244498b6f4d8ee2b6))
* **mcp:** bound the startup sub-project scan ([0796c8a](https://github.com/sunerpy/codegraph-rust/commit/0796c8a4010fbb5d7f8d157244498b6f4d8ee2b6))
* **mcp:** serve MCP 2026-07-28 sessions at a too-broad root ([0796c8a](https://github.com/sunerpy/codegraph-rust/commit/0796c8a4010fbb5d7f8d157244498b6f4d8ee2b6))
* **prompt-hook:** skip a prompt that is entirely an agent message ([0796c8a](https://github.com/sunerpy/codegraph-rust/commit/0796c8a4010fbb5d7f8d157244498b6f4d8ee2b6))
* **rank:** judge non-production folders by the layout above src/ ([0796c8a](https://github.com/sunerpy/codegraph-rust/commit/0796c8a4010fbb5d7f8d157244498b6f4d8ee2b6))
* **resolve:** a C# call on an outside type reaches the project's extension method for it ([0796c8a](https://github.com/sunerpy/codegraph-rust/commit/0796c8a4010fbb5d7f8d157244498b6f4d8ee2b6))
* **resolve:** an imports reference binds the file it names, never its own import statement ([0796c8a](https://github.com/sunerpy/codegraph-rust/commit/0796c8a4010fbb5d7f8d157244498b6f4d8ee2b6))
* **resolve:** language rules for JavaScript, Python, Rust, Go, C/C++, JVM, C#, Swift, Objective-C, PHP, Ruby, Lua, R, Dart, CFML, Solidity and Erlang ([0796c8a](https://github.com/sunerpy/codegraph-rust/commit/0796c8a4010fbb5d7f8d157244498b6f4d8ee2b6))
* **resolve:** name matching stops for receivers no project type explains, test suites and out-of-scope bindings ([0796c8a](https://github.com/sunerpy/codegraph-rust/commit/0796c8a4010fbb5d7f8d157244498b6f4d8ee2b6))
* **resolve:** never offer import statements as name-match candidates ([0796c8a](https://github.com/sunerpy/codegraph-rust/commit/0796c8a4010fbb5d7f8d157244498b6f4d8ee2b6))
* **scan:** honor the repository's .git/info/exclude ([0796c8a](https://github.com/sunerpy/codegraph-rust/commit/0796c8a4010fbb5d7f8d157244498b6f4d8ee2b6))
* **serve:** keep a cold-start MCP session attached to the daemon it starts ([0796c8a](https://github.com/sunerpy/codegraph-rust/commit/0796c8a4010fbb5d7f8d157244498b6f4d8ee2b6))
* **sync:** JavaScript module surfaces and class supertypes converge with a full index ([0796c8a](https://github.com/sunerpy/codegraph-rust/commit/0796c8a4010fbb5d7f8d157244498b6f4d8ee2b6))
* **sync:** re-resolve dependents when tsconfig paths, package.json, C# project files, Cargo or pubspec manifests change ([0796c8a](https://github.com/sunerpy/codegraph-rust/commit/0796c8a4010fbb5d7f8d157244498b6f4d8ee2b6))
* **sync:** retry failed imports and qualified references when what they name appears ([0796c8a](https://github.com/sunerpy/codegraph-rust/commit/0796c8a4010fbb5d7f8d157244498b6f4d8ee2b6))
* **ui:** directed Flow finds its ends by exact names and prefers named routes ([0796c8a](https://github.com/sunerpy/codegraph-rust/commit/0796c8a4010fbb5d7f8d157244498b6f4d8ee2b6))
* **ui:** key viewer lists by id ([0796c8a](https://github.com/sunerpy/codegraph-rust/commit/0796c8a4010fbb5d7f8d157244498b6f4d8ee2b6))
* **ui:** move past a permission-denied viewer port ([0796c8a](https://github.com/sunerpy/codegraph-rust/commit/0796c8a4010fbb5d7f8d157244498b6f4d8ee2b6))
* **watch:** rescan the project when the watcher may have lost events ([0796c8a](https://github.com/sunerpy/codegraph-rust/commit/0796c8a4010fbb5d7f8d157244498b6f4d8ee2b6))
* **windows:** hide the console window of every git call ([0796c8a](https://github.com/sunerpy/codegraph-rust/commit/0796c8a4010fbb5d7f8d157244498b6f4d8ee2b6))


### Performance Improvements

* **cli:** turn transparent huge pages off only for a full index ([0796c8a](https://github.com/sunerpy/codegraph-rust/commit/0796c8a4010fbb5d7f8d157244498b6f4d8ee2b6))
* **extract:** reuse one tree cursor per value-reference scan ([0796c8a](https://github.com/sunerpy/codegraph-rust/commit/0796c8a4010fbb5d7f8d157244498b6f4d8ee2b6))
* **resolve:** keep name resolution linear when a repository repeats a name many times ([0796c8a](https://github.com/sunerpy/codegraph-rust/commit/0796c8a4010fbb5d7f8d157244498b6f4d8ee2b6))
* **resolve:** keep only handles in the snapshot's node lists ([0796c8a](https://github.com/sunerpy/codegraph-rust/commit/0796c8a4010fbb5d7f8d157244498b6f4d8ee2b6))
* **resolve:** strip JavaScript comments without copying the text into characters ([0796c8a](https://github.com/sunerpy/codegraph-rust/commit/0796c8a4010fbb5d7f8d157244498b6f4d8ee2b6))
* **store:** keep resolved references so sync re-resolves dependents without re-extracting them ([0796c8a](https://github.com/sunerpy/codegraph-rust/commit/0796c8a4010fbb5d7f8d157244498b6f4d8ee2b6))
* **store:** stop memory-mapping the database during a full index ([0796c8a](https://github.com/sunerpy/codegraph-rust/commit/0796c8a4010fbb5d7f8d157244498b6f4d8ee2b6))
* **sync:** extract the dependent files of a sync in parallel ([0796c8a](https://github.com/sunerpy/codegraph-rust/commit/0796c8a4010fbb5d7f8d157244498b6f4d8ee2b6))

## [0.54.0](https://github.com/sunerpy/codegraph-rust/compare/v0.53.3...v0.54.0) (2026-10-08)


### Features

* **init:** write a self-scoped .gitignore inside the index root ([c9924e4](https://github.com/sunerpy/codegraph-rust/commit/c9924e4ce626f273601e0cbc4fd0aec624ba4bd7))

## [0.53.3](https://github.com/sunerpy/codegraph-rust/compare/v0.53.2...v0.53.3) (2026-10-03)


### Bug Fixes

* **cli:** pad the kind column in search, callers, callees and impact ([#314](https://github.com/sunerpy/codegraph-rust/issues/314)) ([72eefae](https://github.com/sunerpy/codegraph-rust/commit/72eefae04610a326e74f6a2119a30c1e26ad4704))

## [0.53.2](https://github.com/sunerpy/codegraph-rust/compare/v0.53.1...v0.53.2) (2026-10-03)


### Performance Improvements

* **cli:** allocate through mimalloc in the musl release builds ([#310](https://github.com/sunerpy/codegraph-rust/issues/310)) ([a52a64c](https://github.com/sunerpy/codegraph-rust/commit/a52a64c6e1efdc34ccc997709ddb02616c69bcf8))

## [0.53.1](https://github.com/sunerpy/codegraph-rust/compare/v0.53.0...v0.53.1) (2026-10-03)


### Bug Fixes

* **resolve:** keep Rust method calls that lost their receiver off functions and std names ([#307](https://github.com/sunerpy/codegraph-rust/issues/307)) ([f9f96c3](https://github.com/sunerpy/codegraph-rust/commit/f9f96c33e1b4689a08bc4c0dce2a9ba755283341))

## [0.53.0](https://github.com/sunerpy/codegraph-rust/compare/v0.52.2...v0.53.0) (2026-10-03)


### Features

* **ui:** direction D design and a light theme ([#300](https://github.com/sunerpy/codegraph-rust/issues/300)) ([fee9ae7](https://github.com/sunerpy/codegraph-rust/commit/fee9ae78a78993dd677f0c0dfe643ca19e2e0aad))
* **ui:** serve the upstream browser viewer ([#298](https://github.com/sunerpy/codegraph-rust/issues/298)) ([143752a](https://github.com/sunerpy/codegraph-rust/commit/143752aabea7b3a7e888efea6c61323dbec14101))


### Bug Fixes

* **sync:** re-resolve every edge a name's candidate change can move ([#303](https://github.com/sunerpy/codegraph-rust/issues/303)) ([a35e065](https://github.com/sunerpy/codegraph-rust/commit/a35e065e7ab984aa00ef9d4d46d6b5f2334599d7))

## [0.52.2](https://github.com/sunerpy/codegraph-rust/compare/v0.52.1...v0.52.2) (2026-10-01)


### Bug Fixes

* **resolve:** bind store actions only inside stores a Zustand factory built ([ff52e5c](https://github.com/sunerpy/codegraph-rust/commit/ff52e5ceb7a73c13ca30c530b0b4447bebf8aea2))
* **resolve:** construct from a literal past initializer_list overloads ([ff52e5c](https://github.com/sunerpy/codegraph-rust/commit/ff52e5ceb7a73c13ca30c530b0b4447bebf8aea2))
* **resolve:** evaluate whole #if expressions three-valued ([ff52e5c](https://github.com/sunerpy/codegraph-rust/commit/ff52e5ceb7a73c13ca30c530b0b4447bebf8aea2))
* **resolve:** leave a method value with an unknowable receiver unresolved ([ff52e5c](https://github.com/sunerpy/codegraph-rust/commit/ff52e5ceb7a73c13ca30c530b0b4447bebf8aea2))
* **resolve:** treat only a whole-file #ifndef as an include guard ([ff52e5c](https://github.com/sunerpy/codegraph-rust/commit/ff52e5ceb7a73c13ca30c530b0b4447bebf8aea2))

## [0.52.1](https://github.com/sunerpy/codegraph-rust/compare/v0.52.0...v0.52.1) (2026-10-01)


### Bug Fixes

* **extract:** give same-line Vue script functions distinct ids ([#1349](https://github.com/sunerpy/codegraph-rust/issues/1349)) ([436791b](https://github.com/sunerpy/codegraph-rust/commit/436791b7f52ddf4e14fac9398f284d162c9cd0b9))
* **extract:** keep a store initializer's own calls on the store ([436791b](https://github.com/sunerpy/codegraph-rust/commit/436791b7f52ddf4e14fac9398f284d162c9cd0b9))
* **mcp:** never claim that gap markers name every elided symbol ([436791b](https://github.com/sunerpy/codegraph-rust/commit/436791b7f52ddf4e14fac9398f284d162c9cd0b9))
* **resolve:** prefer an explicit default binding over an exported component ([436791b](https://github.com/sunerpy/codegraph-rust/commit/436791b7f52ddf4e14fac9398f284d162c9cd0b9))

## [0.52.0](https://github.com/sunerpy/codegraph-rust/compare/v0.51.0...v0.52.0) (2026-10-01)


### Features

* **scan:** follow symlinked files and directories ([#935](https://github.com/sunerpy/codegraph-rust/issues/935)) ([a10ede3](https://github.com/sunerpy/codegraph-rust/commit/a10ede33df7e6e7169f2d64a7dc1d97289085264))
* **status:** answer pending changes from git's candidates when git sees every change ([#1878](https://github.com/sunerpy/codegraph-rust/issues/1878)) ([a572fb5](https://github.com/sunerpy/codegraph-rust/commit/a572fb55b405af98d1dac9d7931797792a8d5def))
* **watch:** follow the scan's symlinks with live watches ([#770](https://github.com/sunerpy/codegraph-rust/issues/770)) ([a10ede3](https://github.com/sunerpy/codegraph-rust/commit/a10ede33df7e6e7169f2d64a7dc1d97289085264))


### Bug Fixes

* **sync:** keep the files a full sync's own scan indexes ([#286](https://github.com/sunerpy/codegraph-rust/issues/286)) ([f23b0bd](https://github.com/sunerpy/codegraph-rust/commit/f23b0bdc74fd652e700f0c09351c142c0c30249e))
* **sync:** re-read files behind new, retargeted or unrecorded symlinks ([a10ede3](https://github.com/sunerpy/codegraph-rust/commit/a10ede33df7e6e7169f2d64a7dc1d97289085264))

## [0.51.0](https://github.com/sunerpy/codegraph-rust/compare/v0.50.3...v0.51.0) (2026-10-01)


### ⚠ BREAKING CHANGES

* **install:** always verify release archive checksums

### Features

* **cli:** accept line-numbered file selectors in node ([f8e6039](https://github.com/sunerpy/codegraph-rust/commit/f8e6039fcfa8cac60582bf76ae50dcae4f4502aa))
* **cli:** group callers, callees and impact by definition and report truncation ([f8e6039](https://github.com/sunerpy/codegraph-rust/commit/f8e6039fcfa8cac60582bf76ae50dcae4f4502aa))
* **cli:** report committed but unindexed changes in status and warn on collapsed parses ([f8e6039](https://github.com/sunerpy/codegraph-rust/commit/f8e6039fcfa8cac60582bf76ae50dcae4f4502aa))
* **cli:** report how each caller or callee relates to the symbol ([227f1d2](https://github.com/sunerpy/codegraph-rust/commit/227f1d2e8c05f5a00a1f27c20bed644cd7788928))
* **extract:** index generator callables, TypeScript interface members, nested handlers, CommonJS exports and React handler hooks ([f8e6039](https://github.com/sunerpy/codegraph-rust/commit/f8e6039fcfa8cac60582bf76ae50dcae4f4502aa))
* **extract:** index Python body docstrings ([4231ee5](https://github.com/sunerpy/codegraph-rust/commit/4231ee51bf686df5df6625fed46ea873e00718dd))
* **extract:** name curried-wrapper object members by their key ([4231ee5](https://github.com/sunerpy/codegraph-rust/commit/4231ee51bf686df5df6625fed46ea873e00718dd))
* **extract:** resolve C++ constructor calls and index pure virtual methods, Scala companions and Dart extension types ([f8e6039](https://github.com/sunerpy/codegraph-rust/commit/f8e6039fcfa8cac60582bf76ae50dcae4f4502aa))
* **install:** honor CLAUDE_CONFIG_DIR and CODEX_HOME, write native OpenCode 2 entries and keep Explore loaded ([f8e6039](https://github.com/sunerpy/codegraph-rust/commit/f8e6039fcfa8cac60582bf76ae50dcae4f4502aa))
* **mcp:** keep explicit projectPath projects live-synced through the shared daemon ([f8e6039](https://github.com/sunerpy/codegraph-rust/commit/f8e6039fcfa8cac60582bf76ae50dcae4f4502aa))
* **resolve:** bind Zustand store actions through accessors, destructuring and selectors ([4231ee5](https://github.com/sunerpy/codegraph-rust/commit/4231ee51bf686df5df6625fed46ea873e00718dd))
* **resolve:** record methods passed as callback values as function references ([f8e6039](https://github.com/sunerpy/codegraph-rust/commit/f8e6039fcfa8cac60582bf76ae50dcae4f4502aa))
* **resolve:** resolve default-exported namespace objects and JSX handler values ([227f1d2](https://github.com/sunerpy/codegraph-rust/commit/227f1d2e8c05f5a00a1f27c20bed644cd7788928))


### Bug Fixes

* **c:** judge macro visibility in translation-unit order and merge constructor overloads ([34bc8dc](https://github.com/sunerpy/codegraph-rust/commit/34bc8dcc6b187e074ca700a6a4a2fccaeb8018b9))
* **cpp:** extract function-like macros and construct objects only where a declaration does ([34bc8dc](https://github.com/sunerpy/codegraph-rust/commit/34bc8dcc6b187e074ca700a6a4a2fccaeb8018b9))
* **daemon:** allow one long-lived writer per project with a kernel lock ([f8e6039](https://github.com/sunerpy/codegraph-rust/commit/f8e6039fcfa8cac60582bf76ae50dcae4f4502aa))
* **daemon:** retry a Windows sharing violation when replacing daemon.pid ([bc301b9](https://github.com/sunerpy/codegraph-rust/commit/bc301b9c5ce772136b94d2148fa5bf90c651b881))
* **deps:** update rustls to 0.23.45 for RUSTSEC-2026-0285 ([79cb21c](https://github.com/sunerpy/codegraph-rust/commit/79cb21c81fe67ff9f49f21ec04915df74fa1f09f))
* **explore:** claim complete source only for sections that are complete ([678927c](https://github.com/sunerpy/codegraph-rust/commit/678927cd927923cc6703235726b55a898cbe6243))
* **explore:** explain empty results with bounded lexical diagnostics ([678927c](https://github.com/sunerpy/codegraph-rust/commit/678927cd927923cc6703235726b55a898cbe6243))
* **explore:** flag dynamic imports built from a template or concatenation ([bc301b9](https://github.com/sunerpy/codegraph-rust/commit/bc301b9c5ce772136b94d2148fa5bf90c651b881))
* **explore:** give a windowed cluster's head the whole room it can use ([678927c](https://github.com/sunerpy/codegraph-rust/commit/678927cd927923cc6703235726b55a898cbe6243))
* **explore:** let a named file use the budget the response left unspent ([678927c](https://github.com/sunerpy/codegraph-rust/commit/678927cd927923cc6703235726b55a898cbe6243))
* **explore:** name symbols elided by a file trim ([678927c](https://github.com/sunerpy/codegraph-rust/commit/678927cd927923cc6703235726b55a898cbe6243))
* **explore:** pay named members before incidental ones across clusters ([678927c](https://github.com/sunerpy/codegraph-rust/commit/678927cd927923cc6703235726b55a898cbe6243))
* **explore:** pin only the same-named file that defines the named symbols ([678927c](https://github.com/sunerpy/codegraph-rust/commit/678927cd927923cc6703235726b55a898cbe6243))
* **explore:** return a qualified or line-anchored method's body ([678927c](https://github.com/sunerpy/codegraph-rust/commit/678927cd927923cc6703235726b55a898cbe6243))
* **extract:** bound every source read and skip MPEG-TS clips named .ts ([bc301b9](https://github.com/sunerpy/codegraph-rust/commit/bc301b9c5ce772136b94d2148fa5bf90c651b881))
* **extract:** keep same-line declarations that share a node id ([227f1d2](https://github.com/sunerpy/codegraph-rust/commit/227f1d2e8c05f5a00a1f27c20bed644cd7788928))
* **extract:** read Liquid tags inside {% liquid %} blocks ([bc301b9](https://github.com/sunerpy/codegraph-rust/commit/bc301b9c5ce772136b94d2148fa5bf90c651b881))
* **extract:** read MyBatis and iBatis mappers as upstream does ([bc301b9](https://github.com/sunerpy/codegraph-rust/commit/bc301b9c5ce772136b94d2148fa5bf90c651b881))
* **extract:** recover functions defined through single-argument C/C++ macros ([4231ee5](https://github.com/sunerpy/codegraph-rust/commit/4231ee51bf686df5df6625fed46ea873e00718dd))
* **graph:** re-expand a node reached nearer than before in depth-limited walks ([227f1d2](https://github.com/sunerpy/codegraph-rust/commit/227f1d2e8c05f5a00a1f27c20bed644cd7788928))
* **index:** refuse to retarget an initialized ancestor from an explicit child path ([f8e6039](https://github.com/sunerpy/codegraph-rust/commit/f8e6039fcfa8cac60582bf76ae50dcae4f4502aa))
* **install:** always verify release archive checksums ([79cb21c](https://github.com/sunerpy/codegraph-rust/commit/79cb21c81fe67ff9f49f21ec04915df74fa1f09f))
* **installer:** keep detection read-only for configs it cannot parse ([bc301b9](https://github.com/sunerpy/codegraph-rust/commit/bc301b9c5ce772136b94d2148fa5bf90c651b881))
* **install:** point Windows shell users at the PowerShell installer ([bc301b9](https://github.com/sunerpy/codegraph-rust/commit/bc301b9c5ce772136b94d2148fa5bf90c651b881))
* **mcp:** a database file without a published index is not a root ([bc301b9](https://github.com/sunerpy/codegraph-rust/commit/bc301b9c5ce772136b94d2148fa5bf90c651b881))
* **prompt-hook:** cap injections at 9,000 bytes and skip task-notification envelopes ([f8e6039](https://github.com/sunerpy/codegraph-rust/commit/f8e6039fcfa8cac60582bf76ae50dcae4f4502aa))
* **prompt-hook:** require corroboration for everyday como and wie ([bc301b9](https://github.com/sunerpy/codegraph-rust/commit/bc301b9c5ce772136b94d2148fa5bf90c651b881))
* **resolve:** bind implements to the interface of a value+interface pair ([4231ee5](https://github.com/sunerpy/codegraph-rust/commit/4231ee51bf686df5df6625fed46ea873e00718dd))
* **resolve:** bind Rust self.method() to its impl owner and keep sealed JS modules off cross-file targets ([f8e6039](https://github.com/sunerpy/codegraph-rust/commit/f8e6039fcfa8cac60582bf76ae50dcae4f4502aa))
* **resolve:** enforce cross-file visibility for C statics, private JVM/Swift/Scala/Dart/PHP, Go package-local and Rust module-private definitions ([f8e6039](https://github.com/sunerpy/codegraph-rust/commit/f8e6039fcfa8cac60582bf76ae50dcae4f4502aa))
* **resolve:** follow object-literal member bindings lexically ([4231ee5](https://github.com/sunerpy/codegraph-rust/commit/4231ee51bf686df5df6625fed46ea873e00718dd))
* **resolve:** keep unknown Python import members unresolved ([4231ee5](https://github.com/sunerpy/codegraph-rust/commit/4231ee51bf686df5df6625fed46ea873e00718dd))
* **resolve:** read no file extraction would skip ([bc301b9](https://github.com/sunerpy/codegraph-rust/commit/bc301b9c5ce772136b94d2148fa5bf90c651b881))
* **resolve:** refuse unproven receivers for call results, bare JS and Go calls, this.field and awaited values ([f8e6039](https://github.com/sunerpy/codegraph-rust/commit/f8e6039fcfa8cac60582bf76ae50dcae4f4502aa))
* **resolve:** reject unrelated cross-language matches ([4231ee5](https://github.com/sunerpy/codegraph-rust/commit/4231ee51bf686df5df6625fed46ea873e00718dd))
* **resolve:** require receiver evidence for TS/JS member calls ([4231ee5](https://github.com/sunerpy/codegraph-rust/commit/4231ee51bf686df5df6625fed46ea873e00718dd))
* **resolve:** scope Python and Go method values by their receiver ([227f1d2](https://github.com/sunerpy/codegraph-rust/commit/227f1d2e8c05f5a00a1f27c20bed644cd7788928))
* **resolve:** stop function-like C/C++ macros and aggregates from fabricating calls ([f8e6039](https://github.com/sunerpy/codegraph-rust/commit/f8e6039fcfa8cac60582bf76ae50dcae4f4502aa))
* **scan:** keep JVM packages named build under source roots ([bc301b9](https://github.com/sunerpy/codegraph-rust/commit/bc301b9c5ce772136b94d2148fa5bf90c651b881))
* **scan:** read the root .gitignore with git's rules in scan and watch ([bc301b9](https://github.com/sunerpy/codegraph-rust/commit/bc301b9c5ce772136b94d2148fa5bf90c651b881))
* **store:** rebind edges atomically during incremental sync ([f8e6039](https://github.com/sunerpy/codegraph-rust/commit/f8e6039fcfa8cac60582bf76ae50dcae4f4502aa))
* **sync:** report the pending references a healing sync resolved ([bc301b9](https://github.com/sunerpy/codegraph-rust/commit/bc301b9c5ce772136b94d2148fa5bf90c651b881))
* **watch:** keep a failed sync's batch and owed full reconcile ([bc301b9](https://github.com/sunerpy/codegraph-rust/commit/bc301b9c5ce772136b94d2148fa5bf90c651b881))
* **watch:** recover auto-sync after lock contention and report its health ([bc301b9](https://github.com/sunerpy/codegraph-rust/commit/bc301b9c5ce772136b94d2148fa5bf90c651b881))
* **wsl:** keep WSL off Windows' index on /mnt drives and explain the I/O error ([bc301b9](https://github.com/sunerpy/codegraph-rust/commit/bc301b9c5ce772136b94d2148fa5bf90c651b881))


### Performance Improvements

* **resolve:** answer each file-existence probe once per pass ([bc301b9](https://github.com/sunerpy/codegraph-rust/commit/bc301b9c5ce772136b94d2148fa5bf90c651b881))
* **resolve:** build per-file source facts once per pass instead of rescanning files per reference ([f8e6039](https://github.com/sunerpy/codegraph-rust/commit/f8e6039fcfa8cac60582bf76ae50dcae4f4502aa))

## [0.50.3](https://github.com/sunerpy/codegraph-rust/compare/v0.50.2...v0.50.3) (2026-09-02)


### Bug Fixes

* **index:** unblock large multi-module indexing ([#267](https://github.com/sunerpy/codegraph-rust/issues/267)) ([540f742](https://github.com/sunerpy/codegraph-rust/commit/540f742cbd204e4b3c614ac690708790d579ed8b))

## [0.50.2](https://github.com/sunerpy/codegraph-rust/compare/v0.50.1...v0.50.2) (2026-09-01)


### Bug Fixes

* **cli:** align node lookup and command guidance ([#265](https://github.com/sunerpy/codegraph-rust/issues/265)) ([1258f3a](https://github.com/sunerpy/codegraph-rust/commit/1258f3af4720277a423e29487e83bb9da10d2a74))

## [0.50.1](https://github.com/sunerpy/codegraph-rust/compare/v0.50.0...v0.50.1) (2026-08-31)


### Bug Fixes

* **cli:** stabilize export and outdated status guidance ([6108538](https://github.com/sunerpy/codegraph-rust/commit/6108538b8c32efabaf975d70bbde58712037d84a))

## [0.50.0](https://github.com/sunerpy/codegraph-rust/compare/v0.49.0...v0.50.0) (2026-08-31)


### Features

* **cli:** complete wave 3 bootstrap and project discovery ([#258](https://github.com/sunerpy/codegraph-rust/issues/258)) ([4e0cbad](https://github.com/sunerpy/codegraph-rust/commit/4e0cbad8aa2225d133675235df290f6c262b8ba9))

## [0.49.0](https://github.com/sunerpy/codegraph-rust/compare/v0.48.3...v0.49.0) (2026-08-31)


### Features

* **search:** port upstream retrieval and ranking controls ([#255](https://github.com/sunerpy/codegraph-rust/issues/255)) ([036330c](https://github.com/sunerpy/codegraph-rust/commit/036330cfe26aae0e775d8847bc030414f9479013))

## [0.48.3](https://github.com/sunerpy/codegraph-rust/compare/v0.48.2...v0.48.3) (2026-08-31)


### Bug Fixes

* normalize alias roots on Windows ([f9ee631](https://github.com/sunerpy/codegraph-rust/commit/f9ee631891e121cf8780679364b864e5ce6e9a6d))
* normalize watcher roots on Windows ([4609c8f](https://github.com/sunerpy/codegraph-rust/commit/4609c8fa0eab29a319da5aa61e82b6c9dbfc48be))
* port upstream graph correctness and watcher reloads ([d42368c](https://github.com/sunerpy/codegraph-rust/commit/d42368c628820cfc49805d0384261e18e1c8e900))
* port upstream graph correctness and watcher reloads ([9d26c70](https://github.com/sunerpy/codegraph-rust/commit/9d26c70ab0c8999a327a54ae0f0d1de0abbe3e24))
* resolve watcher control paths physically ([6b6e0b5](https://github.com/sunerpy/codegraph-rust/commit/6b6e0b504551e2d7fc5ed0d9458f6a9c599d4320))

## [0.48.2](https://github.com/sunerpy/codegraph-rust/compare/v0.48.1...v0.48.2) (2026-08-31)


### Bug Fixes

* **extract:** guard deeply nested syntax trees ([#249](https://github.com/sunerpy/codegraph-rust/issues/249)) ([22f9753](https://github.com/sunerpy/codegraph-rust/commit/22f9753049d91ccad11ffb30184ee4799182b519))

## [0.48.1](https://github.com/sunerpy/codegraph-rust/compare/v0.48.0...v0.48.1) (2026-08-28)


### Bug Fixes

* **store:** allow shared leases on read-only indexes ([#246](https://github.com/sunerpy/codegraph-rust/issues/246)) ([399c70b](https://github.com/sunerpy/codegraph-rust/commit/399c70bb5e6c85f68c0ee842fd877e30be2d9624))

## [0.48.0](https://github.com/sunerpy/codegraph-rust/compare/v0.47.5...v0.48.0) (2026-08-28)


### Features

* **installer:** support Zuno and refresh instructions ([#244](https://github.com/sunerpy/codegraph-rust/issues/244)) ([24670e2](https://github.com/sunerpy/codegraph-rust/commit/24670e2c54f716f690397d57454eb5b5e8c139a3))

## [0.47.5](https://github.com/sunerpy/codegraph-rust/compare/v0.47.4...v0.47.5) (2026-08-27)


### Bug Fixes

* **resolve:** avoid cloning snapshot nodes during resolution ([#242](https://github.com/sunerpy/codegraph-rust/issues/242)) ([fe9f0a7](https://github.com/sunerpy/codegraph-rust/commit/fe9f0a730d6d0253cbe692c49106a42c32af2109))

## [0.47.4](https://github.com/sunerpy/codegraph-rust/compare/v0.47.3...v0.47.4) (2026-08-27)


### Bug Fixes

* **cli:** keep init recovery logs out of progress ([#240](https://github.com/sunerpy/codegraph-rust/issues/240)) ([9c3313b](https://github.com/sunerpy/codegraph-rust/commit/9c3313b3b863b672270e8f3be83791ea19e5436b))

## [0.47.3](https://github.com/sunerpy/codegraph-rust/compare/v0.47.2...v0.47.3) (2026-08-27)


### Bug Fixes

* **resolve:** cache parallel snapshot lookups ([#237](https://github.com/sunerpy/codegraph-rust/issues/237)) ([2b51d68](https://github.com/sunerpy/codegraph-rust/commit/2b51d687bdd1e0cf843bcc0e80afc6e20a1c505b))

## [0.47.2](https://github.com/sunerpy/codegraph-rust/compare/v0.47.1...v0.47.2) (2026-08-27)


### Bug Fixes

* **cli:** expose search subcommand ([#235](https://github.com/sunerpy/codegraph-rust/issues/235)) ([d137412](https://github.com/sunerpy/codegraph-rust/commit/d137412285fd9f5d719195ff5bcb3c8305e088ee))

## [0.47.1](https://github.com/sunerpy/codegraph-rust/compare/v0.47.0...v0.47.1) (2026-08-26)


### Bug Fixes

* **cli:** suppress logger startup banner ([#233](https://github.com/sunerpy/codegraph-rust/issues/233)) ([0f4de74](https://github.com/sunerpy/codegraph-rust/commit/0f4de74c9c8ee0eed06586db81497bc8dfc0b3a1))

## [0.47.0](https://github.com/sunerpy/codegraph-rust/compare/v0.46.3...v0.47.0) (2026-08-26)


### Features

* **cli:** preview agent skill updates ([#231](https://github.com/sunerpy/codegraph-rust/issues/231)) ([f40afdc](https://github.com/sunerpy/codegraph-rust/commit/f40afdcc7132675e30b5ae24ec46792381f7f72f))

## [0.46.3](https://github.com/sunerpy/codegraph-rust/compare/v0.46.2...v0.46.3) (2026-08-23)


### Bug Fixes

* **resolve:** infer a Rust local's type when its `let` is written with spaces ([#229](https://github.com/sunerpy/codegraph-rust/issues/229)) ([b0d07e9](https://github.com/sunerpy/codegraph-rust/commit/b0d07e907282299f4da0885956f3cd6aa21f3469))

## [0.46.2](https://github.com/sunerpy/codegraph-rust/compare/v0.46.1...v0.46.2) (2026-08-22)


### Bug Fixes

* **resolve:** a lone same-named method is not evidence of the receiver's type ([#226](https://github.com/sunerpy/codegraph-rust/issues/226)) ([1c180a4](https://github.com/sunerpy/codegraph-rust/commit/1c180a40325b5ed59ea1e944c257e31cd5c6524e))

## [0.46.1](https://github.com/sunerpy/codegraph-rust/compare/v0.46.0...v0.46.1) (2026-08-20)


### Bug Fixes

* **explore:** render the symbol you asked for, and charge what you spend ([#223](https://github.com/sunerpy/codegraph-rust/issues/223)) ([31326cb](https://github.com/sunerpy/codegraph-rust/commit/31326cb4915c09549f8ec0cb4e37359cb7ea652d))

## [0.46.0](https://github.com/sunerpy/codegraph-rust/compare/v0.45.0...v0.46.0) (2026-08-20)


### Features

* **extract:** detect generated files by their content banner ([#220](https://github.com/sunerpy/codegraph-rust/issues/220)) ([9e75fed](https://github.com/sunerpy/codegraph-rust/commit/9e75fed7e75042ae7e8887c42ad251c520b0df00))

## [0.45.0](https://github.com/sunerpy/codegraph-rust/compare/v0.44.1...v0.45.0) (2026-08-20)


### Features

* **resolve:** bind Tauri commands to their invoke call sites ([#217](https://github.com/sunerpy/codegraph-rust/issues/217)) ([4ef013b](https://github.com/sunerpy/codegraph-rust/commit/4ef013baf224fbe99ced3977af36e822ff6dafa2))

## [0.44.1](https://github.com/sunerpy/codegraph-rust/compare/v0.44.0...v0.44.1) (2026-08-20)


### Bug Fixes

* **resolve:** bind imported members, cross-module Go calls and initializers ([#215](https://github.com/sunerpy/codegraph-rust/issues/215)) ([ffb97d1](https://github.com/sunerpy/codegraph-rust/commit/ffb97d188db749fd7f6f2c85335b7530de6f4071))

## [0.44.0](https://github.com/sunerpy/codegraph-rust/compare/v0.43.3...v0.44.0) (2026-08-20)


### Features

* **extract:** model unions, unit structs and COM interfaces as containers ([#213](https://github.com/sunerpy/codegraph-rust/issues/213)) ([0b365ed](https://github.com/sunerpy/codegraph-rust/commit/0b365ed0e304fbd37665a4c09bc797720c904fd5))

## [0.43.3](https://github.com/sunerpy/codegraph-rust/compare/v0.43.2...v0.43.3) (2026-08-19)


### Bug Fixes

* **resolve:** stop binding calls, imports and supertypes to coincidences ([#211](https://github.com/sunerpy/codegraph-rust/issues/211)) ([b9daa8d](https://github.com/sunerpy/codegraph-rust/commit/b9daa8dc56e56dce453001cd4715743f60cae271))

## [0.43.2](https://github.com/sunerpy/codegraph-rust/compare/v0.43.1...v0.43.2) (2026-08-19)


### Bug Fixes

* **rank:** share one file-classification signal across every surface ([#209](https://github.com/sunerpy/codegraph-rust/issues/209)) ([87dc548](https://github.com/sunerpy/codegraph-rust/commit/87dc548417b0d71512a08405acfd4d0a3a119f8b))

## [0.43.1](https://github.com/sunerpy/codegraph-rust/compare/v0.43.0...v0.43.1) (2026-08-16)


### Bug Fixes

* **zed:** use the codegraph-mcp extension id ([#206](https://github.com/sunerpy/codegraph-rust/issues/206)) ([49a9635](https://github.com/sunerpy/codegraph-rust/commit/49a963560add8c5b138a7230323ae072ce36c0d7))

## [0.43.0](https://github.com/sunerpy/codegraph-rust/compare/v0.42.10...v0.43.0) (2026-08-16)


### Features

* **zed:** rename the extension id and reap superseded binaries ([#203](https://github.com/sunerpy/codegraph-rust/issues/203)) ([188b8b6](https://github.com/sunerpy/codegraph-rust/commit/188b8b68304ba801f4d4c26e113f00c2941f0048))


### Bug Fixes

* **init:** recover a lockless index root instead of dead-ending ([#204](https://github.com/sunerpy/codegraph-rust/issues/204)) ([5175f2a](https://github.com/sunerpy/codegraph-rust/commit/5175f2a12f3c855fb1e3f61bff5c988bd7565e74))

## [0.42.10](https://github.com/sunerpy/codegraph-rust/compare/v0.42.9...v0.42.10) (2026-08-07)


### Bug Fixes

* **sync:** refresh only the reference sites a change can reach ([#201](https://github.com/sunerpy/codegraph-rust/issues/201)) ([5e34385](https://github.com/sunerpy/codegraph-rust/commit/5e34385e3cc21a47b8c6bc6360b889d82c42b025))

## [0.42.9](https://github.com/sunerpy/codegraph-rust/compare/v0.42.8...v0.42.9) (2026-08-04)


### Bug Fixes

* **index:** recover an index whose project was moved or copied ([#199](https://github.com/sunerpy/codegraph-rust/issues/199)) ([8935fba](https://github.com/sunerpy/codegraph-rust/commit/8935fba9800c002f68fca535e71e27e45ece413c))

## [0.42.8](https://github.com/sunerpy/codegraph-rust/compare/v0.42.7...v0.42.8) (2026-08-04)


### Bug Fixes

* **typescript:** follow export aliases and .js specifiers to their source ([#196](https://github.com/sunerpy/codegraph-rust/issues/196)) ([4a17919](https://github.com/sunerpy/codegraph-rust/commit/4a1791926cc55bca8f7a1f2b2030b130d7ed52ef))

## [0.42.7](https://github.com/sunerpy/codegraph-rust/compare/v0.42.6...v0.42.7) (2026-08-04)


### Bug Fixes

* **cli:** name the real state when an index is unreadable ([#194](https://github.com/sunerpy/codegraph-rust/issues/194)) ([20e3f9d](https://github.com/sunerpy/codegraph-rust/commit/20e3f9dac1ee1859076c37faa385c9c2189f7cba))

## [0.42.6](https://github.com/sunerpy/codegraph-rust/compare/v0.42.5...v0.42.6) (2026-08-03)


### Bug Fixes

* **kotlin:** emit callable signatures ([#192](https://github.com/sunerpy/codegraph-rust/issues/192)) ([81628f2](https://github.com/sunerpy/codegraph-rust/commit/81628f265c8f757905f9638b71e4a7fd51665bc5))

## [0.42.5](https://github.com/sunerpy/codegraph-rust/compare/v0.42.4...v0.42.5) (2026-08-03)


### Bug Fixes

* **index:** put the index back in .codegraph ([#190](https://github.com/sunerpy/codegraph-rust/issues/190)) ([5aff695](https://github.com/sunerpy/codegraph-rust/commit/5aff695fecd5a8d0a336ebbd49ad949fa91279dd))

## [0.42.4](https://github.com/sunerpy/codegraph-rust/compare/v0.42.3...v0.42.4) (2026-08-02)


### Bug Fixes

* **python:** resolve bare class references to their classes ([#186](https://github.com/sunerpy/codegraph-rust/issues/186)) ([3b33028](https://github.com/sunerpy/codegraph-rust/commit/3b330281f84ed6079f4ce6c0e5344323cc5f20b7))

## [0.42.3](https://github.com/sunerpy/codegraph-rust/compare/v0.42.2...v0.42.3) (2026-08-01)


### Bug Fixes

* **store:** bound the WAL a killed session leaves behind ([#184](https://github.com/sunerpy/codegraph-rust/issues/184)) ([09a4b4e](https://github.com/sunerpy/codegraph-rust/commit/09a4b4e9d183dabc22ae32c39c4bec9fdba5b696))

## [0.42.2](https://github.com/sunerpy/codegraph-rust/compare/v0.42.1...v0.42.2) (2026-08-01)


### Bug Fixes

* **mcp:** earn the freshness and coverage claims instead of defaulting to them ([#181](https://github.com/sunerpy/codegraph-rust/issues/181)) ([0a2506c](https://github.com/sunerpy/codegraph-rust/commit/0a2506c58604ee2d9747c184e4036f3e84e0595c))

## [0.42.1](https://github.com/sunerpy/codegraph-rust/compare/v0.42.0...v0.42.1) (2026-08-01)


### Bug Fixes

* **installer:** stop the Codex TOML editor from destroying user config ([#178](https://github.com/sunerpy/codegraph-rust/issues/178)) ([88e7773](https://github.com/sunerpy/codegraph-rust/commit/88e77730c3ed61e17db56e601c11f46755daafd5))

## [0.42.0](https://github.com/sunerpy/codegraph-rust/compare/v0.41.0...v0.42.0) (2026-07-31)


### Features

* **mcp:** upgrade rmcp to 3.0.1 and serve MCP 2026-07-28 ([#177](https://github.com/sunerpy/codegraph-rust/issues/177)) ([e2604a5](https://github.com/sunerpy/codegraph-rust/commit/e2604a5b619946c4282db5abd90724ee6a0ab64f))
* surface stdio MCP processes and fix Godot reading gaps ([#175](https://github.com/sunerpy/codegraph-rust/issues/175)) ([3e60eba](https://github.com/sunerpy/codegraph-rust/commit/3e60eba833f9c1f64e34e398d5ffd0c66b9d271d))

## [0.41.0](https://github.com/sunerpy/codegraph-rust/compare/v0.40.4...v0.41.0) (2026-07-30)


### Features

* sync portable fixes from upstream colby v1.5.0 ([#173](https://github.com/sunerpy/codegraph-rust/issues/173)) ([5d795a5](https://github.com/sunerpy/codegraph-rust/commit/5d795a5729c98da0728ecfcf85c02523397297c9))

## [0.40.4](https://github.com/sunerpy/codegraph-rust/compare/v0.40.3...v0.40.4) (2026-07-24)


### Bug Fixes

* **watch:** clear ambient git env so repo detection honors current_dir ([#171](https://github.com/sunerpy/codegraph-rust/issues/171)) ([9a9e67f](https://github.com/sunerpy/codegraph-rust/commit/9a9e67fca7629f2d39741ab62af7ce48a2643d4a))

## [0.40.3](https://github.com/sunerpy/codegraph-rust/compare/v0.40.2...v0.40.3) (2026-07-24)


### Bug Fixes

* **react:** avoid UTF-8 boundary panics ([#167](https://github.com/sunerpy/codegraph-rust/issues/167)) ([ff0d504](https://github.com/sunerpy/codegraph-rust/commit/ff0d504662f835d04fa3ae56ce4390c1780d8f87))

## [0.40.2](https://github.com/sunerpy/codegraph-rust/compare/v0.40.1...v0.40.2) (2026-07-20)


### Bug Fixes

* **watch:** prevent native watcher handle leaks ([#165](https://github.com/sunerpy/codegraph-rust/issues/165)) ([a469ae4](https://github.com/sunerpy/codegraph-rust/commit/a469ae4d811a7d35a7036b73fddbac5f6157fccd))

## [0.40.1](https://github.com/sunerpy/codegraph-rust/compare/v0.40.0...v0.40.1) (2026-07-19)


### Bug Fixes

* **installer:** trim codegraph skill description under Codex's 1024-char limit ([#163](https://github.com/sunerpy/codegraph-rust/issues/163)) ([bc7fc3b](https://github.com/sunerpy/codegraph-rust/commit/bc7fc3b1c716c63f58ba674f6f47f496b208a30d))

## [0.40.0](https://github.com/sunerpy/codegraph-rust/compare/v0.39.0...v0.40.0) (2026-07-17)


### Features

* **godot:** resolve UID-form autoloads and unify resource impact queries ([#161](https://github.com/sunerpy/codegraph-rust/issues/161)) ([b005a18](https://github.com/sunerpy/codegraph-rust/commit/b005a180285946934216ccdca1eb3bcdf6e9b981))

## [0.39.0](https://github.com/sunerpy/codegraph-rust/compare/v0.38.0...v0.39.0) (2026-07-16)


### Features

* **extraction:** index CFML (.cfc/.cfm/.cfs) at the extraction tier ([#159](https://github.com/sunerpy/codegraph-rust/issues/159)) ([8bb07fa](https://github.com/sunerpy/codegraph-rust/commit/8bb07fafcff1a14d02c796774e76eaab9692c281))

## [0.38.0](https://github.com/sunerpy/codegraph-rust/compare/v0.37.0...v0.38.0) (2026-07-16)


### Features

* **extraction:** index Erlang (.erl/.hrl) at the extraction tier ([#157](https://github.com/sunerpy/codegraph-rust/issues/157)) ([a6f2ad7](https://github.com/sunerpy/codegraph-rust/commit/a6f2ad7c2a1768e2e00baf67033e6c674a187425))

## [0.37.0](https://github.com/sunerpy/codegraph-rust/compare/v0.36.0...v0.37.0) (2026-07-15)


### Features

* **extraction:** index Terraform/HCL (.tf/.tfvars/.tofu) at the extraction tier ([#155](https://github.com/sunerpy/codegraph-rust/issues/155)) ([456b316](https://github.com/sunerpy/codegraph-rust/commit/456b3167c731b2cd5d640bf8722b6230baffa365))

## [0.36.0](https://github.com/sunerpy/codegraph-rust/compare/v0.35.0...v0.36.0) (2026-07-14)


### Features

* **extraction:** index Nix (.nix) at the extraction tier ([#153](https://github.com/sunerpy/codegraph-rust/issues/153)) ([3e03e6a](https://github.com/sunerpy/codegraph-rust/commit/3e03e6a5cafff637f3ab7490d7c9fa56845b61b1))

## [0.35.0](https://github.com/sunerpy/codegraph-rust/compare/v0.34.0...v0.35.0) (2026-07-14)


### Features

* **extraction:** index Solidity (.sol) at the extraction tier ([#151](https://github.com/sunerpy/codegraph-rust/issues/151)) ([beebae7](https://github.com/sunerpy/codegraph-rust/commit/beebae778349102ed3bed47441797ffe70413e31))

## [0.34.0](https://github.com/sunerpy/codegraph-rust/compare/v0.33.0...v0.34.0) (2026-07-14)


### Features

* **extraction:** index ArkTS (.ets) at the extraction tier ([#149](https://github.com/sunerpy/codegraph-rust/issues/149)) ([9a65702](https://github.com/sunerpy/codegraph-rust/commit/9a657025fd51a911a053852e93efe8f9520c9408))

## [0.33.0](https://github.com/sunerpy/codegraph-rust/compare/v0.32.0...v0.33.0) (2026-07-14)


### Features

* **extraction:** index Metal (.metal) and CUDA (.cu/.cuh) via the C++ grammar ([#147](https://github.com/sunerpy/codegraph-rust/issues/147)) ([dfd2b90](https://github.com/sunerpy/codegraph-rust/commit/dfd2b909f45284e7eec55db12887fb3000eda81e))

## [0.32.0](https://github.com/sunerpy/codegraph-rust/compare/v0.31.1...v0.32.0) (2026-07-14)


### Features

* **prompt-hook:** gate context injection by confidence tier ([#145](https://github.com/sunerpy/codegraph-rust/issues/145)) ([9dd4557](https://github.com/sunerpy/codegraph-rust/commit/9dd45570a659e3d034afc620277f17765b08a519))

## [0.31.1](https://github.com/sunerpy/codegraph-rust/compare/v0.31.0...v0.31.1) (2026-07-14)


### Performance Improvements

* **resolve:** bound resolution-tail memory on very large graphs ([#143](https://github.com/sunerpy/codegraph-rust/issues/143)) ([696c681](https://github.com/sunerpy/codegraph-rust/commit/696c681ca0e95dbb8ec6d53a9509c295e4ad380c))

## [0.31.0](https://github.com/sunerpy/codegraph-rust/compare/v0.30.1...v0.31.0) (2026-07-14)


### Features

* **cpp:** namespace-qualified names, template-arg calls, UE class recovery, .h detection ([#141](https://github.com/sunerpy/codegraph-rust/issues/141)) ([1dbc1d5](https://github.com/sunerpy/codegraph-rust/commit/1dbc1d56b1bd05473ebb5d29c2aa2c4a28d6b223))

## [0.30.1](https://github.com/sunerpy/codegraph-rust/compare/v0.30.0...v0.30.1) (2026-07-14)


### Bug Fixes

* **php:** resolve method calls through $this-&gt; property on its declared type ([#139](https://github.com/sunerpy/codegraph-rust/issues/139)) ([9581bc2](https://github.com/sunerpy/codegraph-rust/commit/9581bc2ed96b034d1980585a88c6cb74f1391c86))

## [0.30.0](https://github.com/sunerpy/codegraph-rust/compare/v0.29.1...v0.30.0) (2026-07-14)


### Features

* **config:** add `include` to force gitignored first-party source into the index ([#137](https://github.com/sunerpy/codegraph-rust/issues/137)) ([69a5a2b](https://github.com/sunerpy/codegraph-rust/commit/69a5a2b5fe24764b4d6b01b87c42d51306b13f20))

## [0.29.1](https://github.com/sunerpy/codegraph-rust/compare/v0.29.0...v0.29.1) (2026-07-14)


### Bug Fixes

* heal interrupted indexes on sync and harden daemon lifecycle + WAL ([#135](https://github.com/sunerpy/codegraph-rust/issues/135)) ([fe3d899](https://github.com/sunerpy/codegraph-rust/commit/fe3d89989347036974459607a34833e21799ca70))

## [0.29.0](https://github.com/sunerpy/codegraph-rust/compare/v0.28.4...v0.29.0) (2026-07-10)


### Features

* complete Godot static-graph reverse edges and add CLI explore/node ([#133](https://github.com/sunerpy/codegraph-rust/issues/133)) ([158a1e0](https://github.com/sunerpy/codegraph-rust/commit/158a1e0988c38cf9f8b6e330bf71e3af6ef2b6b0))

## [0.28.4](https://github.com/sunerpy/codegraph-rust/compare/v0.28.3...v0.28.4) (2026-07-10)


### Bug Fixes

* **ci:** gate release publish on the tag commit's CI and de-flake reopen test ([#131](https://github.com/sunerpy/codegraph-rust/issues/131)) ([81fcb83](https://github.com/sunerpy/codegraph-rust/commit/81fcb8387d08ff572f40366f88bab07df33c51af))

## [0.28.3](https://github.com/sunerpy/codegraph-rust/compare/v0.28.2...v0.28.3) (2026-07-10)


### Bug Fixes

* **cli:** serve MCP handshake immediately on cold start ([#129](https://github.com/sunerpy/codegraph-rust/issues/129)) ([d0d7298](https://github.com/sunerpy/codegraph-rust/commit/d0d72986fe6617b7cc0730cb26bedc6d5f37098f))

## [0.28.2](https://github.com/sunerpy/codegraph-rust/compare/v0.28.1...v0.28.2) (2026-07-09)


### Bug Fixes

* **cli:** authenticate self-update with GITHUB_TOKEN/GH_TOKEN and hint on rate limit ([#127](https://github.com/sunerpy/codegraph-rust/issues/127)) ([e62dc5c](https://github.com/sunerpy/codegraph-rust/commit/e62dc5cdd5a7506b345ae1d851373c67506a29d1))

## [0.28.1](https://github.com/sunerpy/codegraph-rust/compare/v0.28.0...v0.28.1) (2026-07-07)


### Bug Fixes

* **cli:** list affected files in codegraph affected output ([#125](https://github.com/sunerpy/codegraph-rust/issues/125)) ([e32620f](https://github.com/sunerpy/codegraph-rust/commit/e32620fde6724b46b1ea3ad1e63d05f6d3516a32))

## [0.28.0](https://github.com/sunerpy/codegraph-rust/compare/v0.27.0...v0.28.0) (2026-07-07)


### Features

* **mcp:** rescue a callable's buried signature types in explore ([#1064](https://github.com/sunerpy/codegraph-rust/issues/1064)) ([#123](https://github.com/sunerpy/codegraph-rust/issues/123)) ([7afa2f9](https://github.com/sunerpy/codegraph-rust/commit/7afa2f90fda2adc7e96170989339dcd4b8df67c2))

## [0.27.0](https://github.com/sunerpy/codegraph-rust/compare/v0.26.0...v0.27.0) (2026-07-07)


### Features

* **extract:** extract C++ class/struct inheritance incl. templated bases ([#1043](https://github.com/sunerpy/codegraph-rust/issues/1043)) ([#121](https://github.com/sunerpy/codegraph-rust/issues/121)) ([3657f15](https://github.com/sunerpy/codegraph-rust/commit/3657f1573c4a9195b55dc67caea74ef6e3d1a0f5))

## [0.26.0](https://github.com/sunerpy/codegraph-rust/compare/v0.25.6...v0.26.0) (2026-07-06)


### Features

* **resolve:** infer method-call receiver types across languages and prefer same-file targets ([#119](https://github.com/sunerpy/codegraph-rust/issues/119)) ([d807080](https://github.com/sunerpy/codegraph-rust/commit/d807080d98b2ae3eb50be1a85df918e3cebd03f2))

## [0.25.6](https://github.com/sunerpy/codegraph-rust/compare/v0.25.5...v0.25.6) (2026-07-06)


### Bug Fixes

* **extract:** extract Ruby receiver.method calls and record .new instantiation ([#1110](https://github.com/sunerpy/codegraph-rust/issues/1110)) ([#117](https://github.com/sunerpy/codegraph-rust/issues/117)) ([468446a](https://github.com/sunerpy/codegraph-rust/commit/468446a4ea1646074e14b7b1d09c8abaad04390d))

## [0.25.5](https://github.com/sunerpy/codegraph-rust/compare/v0.25.4...v0.25.5) (2026-07-06)


### Bug Fixes

* **extract:** recover garbled C++ names, skip forward decls, and record stack construction ([#115](https://github.com/sunerpy/codegraph-rust/issues/115)) ([530270c](https://github.com/sunerpy/codegraph-rust/commit/530270ca289a10f18cf954fc535d9493fadb24c3))

## [0.25.4](https://github.com/sunerpy/codegraph-rust/compare/v0.25.3...v0.25.4) (2026-07-06)


### Bug Fixes

* **graph:** complete edge sets and correct node limits in traversal ([#1086](https://github.com/sunerpy/codegraph-rust/issues/1086), [#1087](https://github.com/sunerpy/codegraph-rust/issues/1087), [#1089](https://github.com/sunerpy/codegraph-rust/issues/1089), [#1090](https://github.com/sunerpy/codegraph-rust/issues/1090)) ([#113](https://github.com/sunerpy/codegraph-rust/issues/113)) ([58b25d2](https://github.com/sunerpy/codegraph-rust/commit/58b25d2517149a18cd91e019d608779775bf0868))

## [0.25.3](https://github.com/sunerpy/codegraph-rust/compare/v0.25.2...v0.25.3) (2026-07-06)


### Bug Fixes

* **cli:** stop nonsensical query score %, exclude Android res/, back off failing auto-sync ([#111](https://github.com/sunerpy/codegraph-rust/issues/111)) ([14d1004](https://github.com/sunerpy/codegraph-rust/commit/14d10041cc5a45f540989201d0f10896b9e2cca8))

## [0.25.2](https://github.com/sunerpy/codegraph-rust/compare/v0.25.1...v0.25.2) (2026-07-06)


### Bug Fixes

* **store:** dedup edges with a UNIQUE identity index ([#1034](https://github.com/sunerpy/codegraph-rust/issues/1034)) ([#109](https://github.com/sunerpy/codegraph-rust/issues/109)) ([a7d4883](https://github.com/sunerpy/codegraph-rust/commit/a7d4883ab43832cf09e3ff230323b32fcbd87f76))

## [0.25.1](https://github.com/sunerpy/codegraph-rust/compare/v0.25.0...v0.25.1) (2026-07-06)


### Bug Fixes

* **godot:** resolve autoload calls and signal handlers, unify impact with audit ([#107](https://github.com/sunerpy/codegraph-rust/issues/107)) ([2d933a5](https://github.com/sunerpy/codegraph-rust/commit/2d933a5b38afe48358ae55687e65061314fb1a1b))

## [0.25.0](https://github.com/sunerpy/codegraph-rust/compare/v0.24.0...v0.25.0) (2026-07-05)


### Features

* **mcp:** migrate to the official rmcp SDK with async daemon, HTTP mode, and 95% coverage ([#105](https://github.com/sunerpy/codegraph-rust/issues/105)) ([56f757b](https://github.com/sunerpy/codegraph-rust/commit/56f757b4990c57b3ae5647559f4c01d62e205f99))

## [0.24.0](https://github.com/sunerpy/codegraph-rust/compare/v0.23.1...v0.24.0) (2026-07-01)


### Features

* **godot:** static graph fixes — res:// paths, ClassName.member resolution & qualified queries, impact input, reasons.target ([#103](https://github.com/sunerpy/codegraph-rust/issues/103)) ([364ebd8](https://github.com/sunerpy/codegraph-rust/commit/364ebd8cd0935db551c009d877026658307089b6))

## [0.23.1](https://github.com/sunerpy/codegraph-rust/compare/v0.23.0...v0.23.1) (2026-07-01)


### Bug Fixes

* **cli:** skip self-update download prompt when already on the latest version ([#101](https://github.com/sunerpy/codegraph-rust/issues/101)) ([2244c62](https://github.com/sunerpy/codegraph-rust/commit/2244c628f72f4c96ba77e0284f345b9fde802572))

## [0.23.0](https://github.com/sunerpy/codegraph-rust/compare/v0.22.0...v0.23.0) (2026-07-01)


### Features

* **godot:** richer edge subkinds and verifyPlan for the static graph ([#99](https://github.com/sunerpy/codegraph-rust/issues/99)) ([0c51ff3](https://github.com/sunerpy/codegraph-rust/commit/0c51ff3a8e3748a38eb6301f27d9b38fc22160dc))

## [0.22.0](https://github.com/sunerpy/codegraph-rust/compare/v0.21.0...v0.22.0) (2026-07-01)


### Features

* **installer:** add Trae and Qoder targets, read-only global Kiro entry, IDE docs ([#97](https://github.com/sunerpy/codegraph-rust/issues/97)) ([6b14f0e](https://github.com/sunerpy/codegraph-rust/commit/6b14f0e4057ae413936cf5ca655387f8a5d15bcc))

## [0.21.0](https://github.com/sunerpy/codegraph-rust/compare/v0.20.1...v0.21.0) (2026-06-30)


### Features

* **mcp:** always expose tools and require projectPath when no default project ([#94](https://github.com/sunerpy/codegraph-rust/issues/94)) ([#95](https://github.com/sunerpy/codegraph-rust/issues/95)) ([f4ec1bc](https://github.com/sunerpy/codegraph-rust/commit/f4ec1bc8e95bf728023fc8a7de835e511d9afd16))

## [0.20.1](https://github.com/sunerpy/codegraph-rust/compare/v0.20.0...v0.20.1) (2026-06-28)


### Bug Fixes

* **daemon:** enrich watcher sync log with timestamp, filenames, and counts ([#92](https://github.com/sunerpy/codegraph-rust/issues/92)) ([7a29cc4](https://github.com/sunerpy/codegraph-rust/commit/7a29cc4bb8fc97494022f47450be062efae6b1b3))

## [0.20.0](https://github.com/sunerpy/codegraph-rust/compare/v0.19.0...v0.20.0) (2026-06-28)


### Features

* port colby v1.1.2 (readOnlyHint, daemon FS fallback, name-ceiling, exclude, swift computed props) ([#90](https://github.com/sunerpy/codegraph-rust/issues/90)) ([c7e828a](https://github.com/sunerpy/codegraph-rust/commit/c7e828afbe52d873b1de46881607b5095044dddd))

## [0.19.0](https://github.com/sunerpy/codegraph-rust/compare/v0.18.0...v0.19.0) (2026-06-28)


### Features

* **graph:** add Godot edge subkind, impact target/verify-plan, orphan confidence ([#88](https://github.com/sunerpy/codegraph-rust/issues/88)) ([270a5e6](https://github.com/sunerpy/codegraph-rust/commit/270a5e693d397b3a9e4b86c4a3c7d725bfe7b0f6))

## [0.18.0](https://github.com/sunerpy/codegraph-rust/compare/v0.17.0...v0.18.0) (2026-06-27)


### Features

* **cli:** add files --language, audit include/exclude, impact edgeKind, accurate symbol count ([#87](https://github.com/sunerpy/codegraph-rust/issues/87)) ([8b07975](https://github.com/sunerpy/codegraph-rust/commit/8b0797578e1204d7d0aaa69cd17c1c16b0209c75))


### Bug Fixes

* **graph:** stop audit --dangling reporting bare signal methods as missing paths ([#85](https://github.com/sunerpy/codegraph-rust/issues/85)) ([091b3f3](https://github.com/sunerpy/codegraph-rust/commit/091b3f39983cf4c94d9a8bd3ce9baedc89775314))

## [0.17.0](https://github.com/sunerpy/codegraph-rust/compare/v0.16.1...v0.17.0) (2026-06-27)


### Features

* **graph:** add read-only Godot resource audit (orphan/dangling/impact) ([#82](https://github.com/sunerpy/codegraph-rust/issues/82)) ([7f80b0f](https://github.com/sunerpy/codegraph-rust/commit/7f80b0f10314951a5e9f808ca3ec0138c97834b0))
* **resolve:** add opt-in Godot idFields DSL indexing via godot:id sentinels ([#84](https://github.com/sunerpy/codegraph-rust/issues/84)) ([54bf901](https://github.com/sunerpy/codegraph-rust/commit/54bf901ec89dc97e1dd75fe36e1d02caa4e3ec06))

## [0.16.1](https://github.com/sunerpy/codegraph-rust/compare/v0.16.0...v0.16.1) (2026-06-26)


### Bug Fixes

* **daemon:** reap detached daemon child to avoid zombie ([#80](https://github.com/sunerpy/codegraph-rust/issues/80)) ([bc1d828](https://github.com/sunerpy/codegraph-rust/commit/bc1d828a7cd4f94e81f24c7e6f376ef3e73e96de))

## [0.16.0](https://github.com/sunerpy/codegraph-rust/compare/v0.15.8...v0.16.0) (2026-06-26)


### Features

* **cli:** add init --target to wire project-level editor MCP config ([#78](https://github.com/sunerpy/codegraph-rust/issues/78)) ([7301477](https://github.com/sunerpy/codegraph-rust/commit/7301477077ae712a52c295baa987ab623b291507))

## [0.15.8](https://github.com/sunerpy/codegraph-rust/compare/v0.15.7...v0.15.8) (2026-06-26)


### Bug Fixes

* **installer:** never write a broken global Kiro --path ([#76](https://github.com/sunerpy/codegraph-rust/issues/76)) ([2572eb2](https://github.com/sunerpy/codegraph-rust/commit/2572eb28f1ab1e976e84c44d03ace71d0077b026))

## [0.15.7](https://github.com/sunerpy/codegraph-rust/compare/v0.15.6...v0.15.7) (2026-06-26)


### Bug Fixes

* **mcp:** scope Kiro MCP to project path and guard home-root indexing ([#74](https://github.com/sunerpy/codegraph-rust/issues/74)) ([fd0c049](https://github.com/sunerpy/codegraph-rust/commit/fd0c04948b2679e0648ab6aa153529d54a2b9d95))

## [0.15.6](https://github.com/sunerpy/codegraph-rust/compare/v0.15.5...v0.15.6) (2026-06-25)


### Bug Fixes

* **mcp:** start daemon after client root adoption ([#72](https://github.com/sunerpy/codegraph-rust/issues/72)) ([7fd0ef8](https://github.com/sunerpy/codegraph-rust/commit/7fd0ef81dab8e9a2057a2f543a30e50e1b7102b0))

## [0.15.5](https://github.com/sunerpy/codegraph-rust/compare/v0.15.4...v0.15.5) (2026-06-25)


### Bug Fixes

* **mcp:** discover client roots for home-launched servers ([#70](https://github.com/sunerpy/codegraph-rust/issues/70)) ([f7e1813](https://github.com/sunerpy/codegraph-rust/commit/f7e1813cd5196f96ba11431f02424361e66842b1))

## [0.15.4](https://github.com/sunerpy/codegraph-rust/compare/v0.15.3...v0.15.4) (2026-06-25)


### Bug Fixes

* **cli:** never run daemon/catch-up when launched at $HOME or filesystem root ([#68](https://github.com/sunerpy/codegraph-rust/issues/68)) ([cf34500](https://github.com/sunerpy/codegraph-rust/commit/cf3450026725b6070bd8b16e1bc546fe46edbcc5))

## [0.15.3](https://github.com/sunerpy/codegraph-rust/compare/v0.15.2...v0.15.3) (2026-06-25)


### Bug Fixes

* **daemon:** setsid the detached daemon so init reaps it (no zombie) ([#66](https://github.com/sunerpy/codegraph-rust/issues/66)) ([8d8d26e](https://github.com/sunerpy/codegraph-rust/commit/8d8d26e341ffc8b58756046685be9a7ebbc89029))

## [0.15.2](https://github.com/sunerpy/codegraph-rust/compare/v0.15.1...v0.15.2) (2026-06-25)


### Bug Fixes

* **watch,mcp:** never watch $HOME, prune nested ignore dirs, adopt MCP workspace root ([#64](https://github.com/sunerpy/codegraph-rust/issues/64)) ([be63060](https://github.com/sunerpy/codegraph-rust/commit/be630608f4fb31315c033a875e6f54edfe099d11))

## [0.15.1](https://github.com/sunerpy/codegraph-rust/compare/v0.15.0...v0.15.1) (2026-06-25)


### Bug Fixes

* self-update jumps to latest + watcher prunes ignored dirs (inotify exhaustion / slow MCP startup) ([#62](https://github.com/sunerpy/codegraph-rust/issues/62)) ([da10bd7](https://github.com/sunerpy/codegraph-rust/commit/da10bd7c2a81d157aea6528e6d042c5ca4d6b062))

## [0.15.0](https://github.com/sunerpy/codegraph-rust/compare/v0.14.0...v0.15.0) (2026-06-25)


### Features

* **extract:** ignore Godot .godot/ and addons/ dirs by default ([#60](https://github.com/sunerpy/codegraph-rust/issues/60)) ([8a2dffa](https://github.com/sunerpy/codegraph-rust/commit/8a2dffa326645f82fc6c2a4b53f81267b4c67bee))

## [0.14.0](https://github.com/sunerpy/codegraph-rust/compare/v0.13.0...v0.14.0) (2026-06-25)


### Features

* **graph:** report Godot dynamic reachability instead of false dead-code ([#56](https://github.com/sunerpy/codegraph-rust/issues/56)) ([18d0e2b](https://github.com/sunerpy/codegraph-rust/commit/18d0e2bbd4a73d8f92bcabdb5c8f90acfff54018))
* **resolve:** optional Godot resource DSL hook + Godot docs (L5) ([#58](https://github.com/sunerpy/codegraph-rust/issues/58)) ([de7e5f6](https://github.com/sunerpy/codegraph-rust/commit/de7e5f621f0139dbedd8744553edcbcb4619357d))


### Bug Fixes

* **resolve:** anchor Godot from="." scene connections to the root node ([#59](https://github.com/sunerpy/codegraph-rust/issues/59)) ([2a33e62](https://github.com/sunerpy/codegraph-rust/commit/2a33e62440cb121356b9fbb33bc35dc9d42075b6))

## [0.13.0](https://github.com/sunerpy/codegraph-rust/compare/v0.12.1...v0.13.0) (2026-06-25)


### Features

* **godot:** dynamic GDScript edges + fix determinism flake (L3) ([#53](https://github.com/sunerpy/codegraph-rust/issues/53)) ([2d1e53c](https://github.com/sunerpy/codegraph-rust/commit/2d1e53c1b55d37631e4bfda7464519f16fb0d088))
* **godot:** file ingestion + GodotResolver + project.godot autoload graph (L1) ([#49](https://github.com/sunerpy/codegraph-rust/issues/49)) ([2ecfe5a](https://github.com/sunerpy/codegraph-rust/commit/2ecfe5ab05e4ed9285de45f82b3fc1bd526e1564))
* **godot:** parse .tscn scenes and .tres resources (L2/L4) ([#52](https://github.com/sunerpy/codegraph-rust/issues/52)) ([1269003](https://github.com/sunerpy/codegraph-rust/commit/1269003d1a28da52d9ea026296b6f74a991528b8))
* **resolve:** resolve Godot autoload access cross-file via roster-gated resolve() ([#54](https://github.com/sunerpy/codegraph-rust/issues/54)) ([564fc58](https://github.com/sunerpy/codegraph-rust/commit/564fc58c7b39117042b9939e32bf57a34fddd760))


### Bug Fixes

* **daemon:** bound MCP proxy hello read so a wedged daemon socket never hangs the handshake ([#55](https://github.com/sunerpy/codegraph-rust/issues/55)) ([50580e3](https://github.com/sunerpy/codegraph-rust/commit/50580e3fa7e53c6dbadf82cba5fd8d3075a68a12))

## [0.12.1](https://github.com/sunerpy/codegraph-rust/compare/v0.12.0...v0.12.1) (2026-06-25)


### Bug Fixes

* **mcp:** assert serverInfo.version dynamically so release bumps never break golden ([#45](https://github.com/sunerpy/codegraph-rust/issues/45)) ([1138fe7](https://github.com/sunerpy/codegraph-rust/commit/1138fe7f0c90de1d5421ed1ad2f357f6719dc03e))

## [0.12.0](https://github.com/sunerpy/codegraph-rust/compare/v0.11.0...v0.12.0) (2026-06-25)


### Features

* **installer:** codegraph skill install/update/uninstall/status across 8 agents ([#43](https://github.com/sunerpy/codegraph-rust/issues/43)) ([0c6164f](https://github.com/sunerpy/codegraph-rust/commit/0c6164fe050ce864372ced6e3ff2f5a1eb480b05))

## [0.11.0](https://github.com/sunerpy/codegraph-rust/compare/v0.10.0...v0.11.0) (2026-06-25)


### Features

* **daemon:** shared detached daemon with live file-watch incremental re-index ([#41](https://github.com/sunerpy/codegraph-rust/issues/41)) ([ee9de19](https://github.com/sunerpy/codegraph-rust/commit/ee9de19145ba7827691cc284d1ca7eae2966da75))

## [0.10.0](https://github.com/sunerpy/codegraph-rust/compare/v0.9.0...v0.10.0) (2026-06-24)


### Features

* **extract:** add GDScript (.gd) language support ([#38](https://github.com/sunerpy/codegraph-rust/issues/38)) ([74d799a](https://github.com/sunerpy/codegraph-rust/commit/74d799a1e01248e6e5254202682d322ad5820b85))

## [0.9.0](https://github.com/sunerpy/codegraph-rust/compare/v0.8.0...v0.9.0) (2026-06-24)


### Features

* **index:** real parse progress and parse/persist streaming overlap ([cec7f9a](https://github.com/sunerpy/codegraph-rust/commit/cec7f9ab6ec83921cf70c6900cfef0116948d5b8))

## [0.8.0](https://github.com/sunerpy/codegraph-rust/compare/v0.7.0...v0.8.0) (2026-06-23)


### Features

* **index:** parallelize parsing and reference resolution ([5692768](https://github.com/sunerpy/codegraph-rust/commit/56927686f402a325bc9e4cf984a3b84cf199643f))

## [0.7.0](https://github.com/sunerpy/codegraph-rust/compare/v0.6.0...v0.7.0) (2026-06-23)


### Features

* **index:** show per-phase progress with elapsed time ([1fa33e9](https://github.com/sunerpy/codegraph-rust/commit/1fa33e900bf3a03f2f732f5882833ebc0ee16ff2))

## [0.6.0](https://github.com/sunerpy/codegraph-rust/compare/v0.5.3...v0.6.0) (2026-06-23)


### Features

* **index:** styled progress bar for index and sync ([6abc762](https://github.com/sunerpy/codegraph-rust/commit/6abc7628f6fdf24f2ac4ff41dd00759237d3eb9a))

## [0.5.3](https://github.com/sunerpy/codegraph-rust/compare/v0.5.2...v0.5.3) (2026-06-22)


### Bug Fixes

* **deps:** bump quinn-proto to 0.11.15 for RUSTSEC-2026-0185 ([c6a1c4c](https://github.com/sunerpy/codegraph-rust/commit/c6a1c4c53f5a2ba899e3dd9813b392e4dea6681b))

## [0.5.2](https://github.com/sunerpy/codegraph-rust/compare/v0.5.1...v0.5.2) (2026-06-22)


### Bug Fixes

* **cli:** default serve --mcp project to the current directory ([26be9df](https://github.com/sunerpy/codegraph-rust/commit/26be9df27a2061fe58b5f939230dc693ef42796b))

## [0.5.1](https://github.com/sunerpy/codegraph-rust/compare/v0.5.0...v0.5.1) (2026-06-22)


### Bug Fixes

* **cli:** enable self_update zip extraction for Windows releases ([d4f7766](https://github.com/sunerpy/codegraph-rust/commit/d4f776691bcd2832b2b1727003cada8c2017a712))

## [0.5.0](https://github.com/sunerpy/codegraph-rust/compare/v0.4.0...v0.5.0) (2026-06-22)


### Features

* **cli:** one-command shell completion install (completions --install) ([c7961b7](https://github.com/sunerpy/codegraph-rust/commit/c7961b7cfe137060d3783ff178f47f6dea9041c4))

## [0.4.0](https://github.com/sunerpy/codegraph-rust/compare/v0.3.0...v0.4.0) (2026-06-22)


### Features

* **install:** one-liner install scripts, Windows ARM64 target, completions, release gating, slim READMEs ([#17](https://github.com/sunerpy/codegraph-rust/issues/17)) ([9504080](https://github.com/sunerpy/codegraph-rust/commit/95040800bbe5be6d34a5ee9e80c0322a496cc716))

## [0.3.0](https://github.com/sunerpy/codegraph-rust/compare/v0.2.1...v0.3.0) (2026-06-22)


### Features

* **daemon:** cross-platform Windows support via named-pipe IPC ([f742a43](https://github.com/sunerpy/codegraph-rust/commit/f742a43fa3a21fd504ad3f86de3e8e2793ca9971))

## [0.2.1](https://github.com/sunerpy/codegraph-rust/compare/v0.2.0...v0.2.1) (2026-06-22)


### Bug Fixes

* **build:** drop pinned inter-crate version requirements so workspace bumps build ([#13](https://github.com/sunerpy/codegraph-rust/issues/13)) ([e836c0f](https://github.com/sunerpy/codegraph-rust/commit/e836c0f5225d21671eda66d2a35384e27c54b0fe))

## [0.2.0](https://github.com/sunerpy/codegraph-rust/compare/v0.1.2...v0.2.0) (2026-06-22)


### Features

* **cli:** add version + self-update commands and parameterized installer tests ([#11](https://github.com/sunerpy/codegraph-rust/issues/11)) ([62bb65d](https://github.com/sunerpy/codegraph-rust/commit/62bb65dd5c5f92265693b173d9e188ed216eb713))

## [0.1.2](https://github.com/sunerpy/codegraph-rust/compare/v0.1.1...v0.1.2) (2026-06-22)


### Bug Fixes

* **installer:** preserve comments and key order when editing agent configs ([#9](https://github.com/sunerpy/codegraph-rust/issues/9)) ([844388a](https://github.com/sunerpy/codegraph-rust/commit/844388af82a7d57b074678f7c5326441aec8d041))

## [0.1.1](https://github.com/sunerpy/codegraph-rust/compare/v0.1.0...v0.1.1) (2026-06-21)


### Bug Fixes

* **installer:** never overwrite JSONC agent configs on parse failure ([#6](https://github.com/sunerpy/codegraph-rust/issues/6)) ([0843ff0](https://github.com/sunerpy/codegraph-rust/commit/0843ff0f9a5b1f55ec29dbd8206795e73df7b416))

## [0.1.0](https://github.com/sunerpy/codegraph-rust/compare/v0.1.0...v0.1.0) (2026-06-21)


### Features

* codegraph-rs 0.1.0 — deterministic tree-sitter + SQLite/FTS5 code knowledge graph ([d1ebef0](https://github.com/sunerpy/codegraph-rust/commit/d1ebef0be8e8b461a12a1ba7326069e96a1ae33b))
