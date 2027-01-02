# Changelog

## [0.73.0](https://github.com/gurinderu/craft/compare/v0.72.0...v0.73.0) (2027-01-01)


### Features

* accept legacy and review plugin names ([7f3292d](https://github.com/gurinderu/craft/commit/7f3292daa15d67f9c12d04f6c1857e6040a8e910))
* check plugin names across manifests ([80f96f9](https://github.com/gurinderu/craft/commit/80f96f9c8e8f70698f2c201eff0bc6ff73b9c0c8))
* **cli:** find OpenCode's copy of the review package at a path inside the tag ([4bdd5ce](https://github.com/gurinderu/craft/commit/4bdd5cebb2b69c8a6aa306b2830447b7178a8b69))
* **cli:** find OpenCode's copy of the review package at a path inside the tag ([844bc21](https://github.com/gurinderu/craft/commit/844bc21a1e89e4171555f47a5ee19da27cb9c9ff))
* **cli:** know the review's agents and engines under both plugin names ([f18b544](https://github.com/gurinderu/craft/commit/f18b54474585bb0773835cb443e2eadc91490f50))
* **gate:** hold each reference to the plugin that carries it ([76626f9](https://github.com/gurinderu/craft/commit/76626f9ec919225147a6d4ef9d79886b61e0fd3e))
* **gate:** judge craft's plugin name in install commands ([c03e26f](https://github.com/gurinderu/craft/commit/c03e26f8d603524c6ae7af9cb6eba525051cd1b2))
* **gate:** judge the plugin prefixes in the docs, evals and review data ([3649b13](https://github.com/gurinderu/craft/commit/3649b1348e735ce575724e4209b163d8c40a5ad3))
* **gate:** judge the plugin prefixes in the docs, evals and review data ([4a86293](https://github.com/gurinderu/craft/commit/4a862937ff26b2c81826fff3edc6c6289b689a01))
* **gate:** judge the plugin's name in install commands ([602c53a](https://github.com/gurinderu/craft/commit/602c53a524a0b075564290da4aa93cf3a2398c33))
* **gate:** refuse a half-done plugin rename in literal names ([4cfcfe4](https://github.com/gurinderu/craft/commit/4cfcfe4b0590147eabc99c453d8ce72cf11704e3))
* **gate:** refuse a half-done plugin rename in literal names ([daed533](https://github.com/gurinderu/craft/commit/daed53342dbceaaa2134d9b76931934f58fd6db2))
* **gate:** refuse a plugin prefix with no literal name left by a half-done rename ([8732e20](https://github.com/gurinderu/craft/commit/8732e2074079c1e1dc5cc23e39bb0b037b3bd70a))
* **gate:** refuse a plugin prefix with no literal name left by a half-done rename ([d8305a2](https://github.com/gurinderu/craft/commit/d8305a2f55b3d64bb3a2d15f2d762873054edca6))
* **review:** take the installed copy that holds the review, under either name ([2d11065](https://github.com/gurinderu/craft/commit/2d11065c6ab9bff6d55ba5392c3cf399164fcb54))
* **xtask:** commit the two plugins' trees to a release branch ([5fb5b5f](https://github.com/gurinderu/craft/commit/5fb5b5f38df40f34e737a4b5be065902aa5265f8))
* **xtask:** commit the two plugins' trees to a release branch ([42efbc8](https://github.com/gurinderu/craft/commit/42efbc8a1c3e1680b934ba20d84208f897cb5cc4))
* **xtask:** give the laid plugins a README and a license ([a3dcf3c](https://github.com/gurinderu/craft/commit/a3dcf3c773e73a04ef70583871c809e51dbf26b6))
* **xtask:** give the laid plugins a README and a license ([e26388c](https://github.com/gurinderu/craft/commit/e26388c38a38cfb2a8b015b295396b8621528831))
* **xtask:** give the laid review plugins their README and license ([c92bf9d](https://github.com/gurinderu/craft/commit/c92bf9d544de8f255789dfbca01f57bbd9497302))
* **xtask:** give the review plugins the license and the README they lack ([2a8f896](https://github.com/gurinderu/craft/commit/2a8f896e1401fb3f17c6471d8283ba41780ae862))
* **xtask:** lay Codex's developer plugin by the delivery marks ([bc16a4d](https://github.com/gurinderu/craft/commit/bc16a4db6556a728ed255c4ab51e68ff9af40bc0))
* **xtask:** lay Codex's developer plugin by the delivery marks ([79fe48f](https://github.com/gurinderu/craft/commit/79fe48fe3ce3b0fcb8f7ed8949072693c2e9b353))
* **xtask:** lay Codex's review plugin by the delivery marks ([6e1300e](https://github.com/gurinderu/craft/commit/6e1300ed27ec186a522d164d138deb6a890d8269))
* **xtask:** lay Codex's review plugin by the delivery marks ([51c63a2](https://github.com/gurinderu/craft/commit/51c63a21b127292c2c2796461f09480be7c8b9ce))
* **xtask:** lay OpenCode's developer package by the delivery marks ([8c4c43e](https://github.com/gurinderu/craft/commit/8c4c43ee2a6dfca4008e5162f106c8f7e57da64b))
* **xtask:** lay OpenCode's developer package by the delivery marks ([951235c](https://github.com/gurinderu/craft/commit/951235cf4f5521ac2555a7d9af70e460b94f1ca1))
* **xtask:** lay OpenCode's review package by the delivery marks ([694f326](https://github.com/gurinderu/craft/commit/694f326f1c92e5abdc03e0ca380108fb3686f412))
* **xtask:** lay OpenCode's review package by the delivery marks ([fef1f9e](https://github.com/gurinderu/craft/commit/fef1f9e99007f12ea4fe450445e7bc2deb4efab9))
* **xtask:** lay the review and developer trees by the delivery marks ([153b8b0](https://github.com/gurinderu/craft/commit/153b8b0d232da606fa5ac4f6b70bc342cf151328))
* **xtask:** lay the review and developer trees by the delivery marks ([a088757](https://github.com/gurinderu/craft/commit/a088757e8ee77a9af79cec53af1ba85e7f5de08f))
* **xtask:** refuse a developer tree whose skill names a shell script it lacks ([69c9026](https://github.com/gurinderu/craft/commit/69c90263beaf6a3cbbb337e09d8e6879c414b497))
* **xtask:** refuse a plugin lay that would go wrong unsaid ([00c3db5](https://github.com/gurinderu/craft/commit/00c3db59ed6d42b48bbd433ae3b2206f78468b1b))
* **xtask:** refuse a plugin lay that would go wrong unsaid ([323ba33](https://github.com/gurinderu/craft/commit/323ba33efc74e455011c5e435fe0e8c5d14ec875))


### Bug Fixes

* allow canonical rubric paths in audit prompt test ([85a477c](https://github.com/gurinderu/craft/commit/85a477cfa2b47f6d13c2f6c57fd722bbaa0a2e23))
* bind marketplace names to their delivery sources ([207c95f](https://github.com/gurinderu/craft/commit/207c95ff65c1229542b5e5a3a59e2a9963f0fa6d))
* **ci:** push the OpenCode branch and its tag together or not at all ([08dba55](https://github.com/gurinderu/craft/commit/08dba5591a3e418e62944201a4d8ddd4e08e9fa0))
* **ci:** push the OpenCode branch and its tag together or not at all ([01620b9](https://github.com/gurinderu/craft/commit/01620b9bba377974633f3293d0d6dc9e8b1fddfa))
* **cli:** pass over a found root that holds none of the review's skills ([9e7a333](https://github.com/gurinderu/craft/commit/9e7a333c2c40557dd421204e5e6dad879be49373))
* **cli:** read a root's skills where its review rules are ([2cf7bba](https://github.com/gurinderu/craft/commit/2cf7bbab5678b7d34ac7e5f29d6e0dcfe041d972))
* **gate:** read an install command that stands alone in a text ([7a1ab17](https://github.com/gurinderu/craft/commit/7a1ab17e7d57c5d0aeef33715d7c356d99535cd7))
* **gate:** read the binary's help text for literal names ([aa5aa90](https://github.com/gurinderu/craft/commit/aa5aa90372f402379653d504a5cf4412abda1fc3))
* keep LF line endings in clones of craft and its plugins ([624f48f](https://github.com/gurinderu/craft/commit/624f48f20b51907436f9ab5525f52fd3ac8ec70c))
* keep LF line endings in every clone ([863e70e](https://github.com/gurinderu/craft/commit/863e70e064b2936c3ddb4537f1f638bfbfe446a6))
* keep LF line endings in the delivery branches too ([87b5c44](https://github.com/gurinderu/craft/commit/87b5c44b078d2365c1c916c5d560d04d750d8def))
* validate source-bound plugin manifest names ([f9ef77a](https://github.com/gurinderu/craft/commit/f9ef77af4998958fbac5540e2120910d91d46b1d))

## [0.72.0](https://github.com/gurinderu/craft/compare/v0.71.2...v0.72.0) (2026-12-27)


### Features

* **cli:** say on the event stream when a run is taken, where it is and whether it finished ([e219f43](https://github.com/gurinderu/craft/commit/e219f4337d886a5ff6c24f49b10d1d9b94c5eff6))
* **opencode:** run review, audit and triage in the background on 2.x ([092755e](https://github.com/gurinderu/craft/commit/092755e586fb8ebdaae57baac2691dd2ed89ec87))
* **opencode:** run review, audit and triage in the background on 2.x ([4cd88ca](https://github.com/gurinderu/craft/commit/4cd88ca4f9c8c528d204a291696bc0342c4675d0))
* **review:** give the review its own Rust topic rubrics ([948a1cf](https://github.com/gurinderu/craft/commit/948a1cf8f1e22a61a5a5be001e89b76d61127cce))
* **review:** load the Rust topics from rust-review's own rubric files ([3737003](https://github.com/gurinderu/craft/commit/373700350af3de342cd1f5071cb5151c3f24ae26))
* **skills:** move the nine Rust topic skills to the developer delivery ([995806d](https://github.com/gurinderu/craft/commit/995806d656321314d5641d64e54c044b4e8a7131))


### Bug Fixes

* **cli:** say in a run's last event whether its answer names the way to go on ([9c16903](https://github.com/gurinderu/craft/commit/9c1690315eb425ba09fe1cc45185b0b52e8c0c53))
* **opencode:** deliver a background run's end safely and with one way to go on ([f446ba4](https://github.com/gurinderu/craft/commit/f446ba4571e9d07e9e666f8c1d76e5d709f48546))
* **opencode:** never call an answered background run lost, and say once how to go on ([227ee78](https://github.com/gurinderu/craft/commit/227ee786dd4edde12b8a8be7d45235549fc4e54d))
* **opencode:** never call an answered background run lost, and say once how to go on ([db5bf18](https://github.com/gurinderu/craft/commit/db5bf182ab564bec1f9b7e1e712614b5e536b008))
* **review:** find the topic rubric an older run names as a skill ([78fea43](https://github.com/gurinderu/craft/commit/78fea43a1dc8c17a283be1face57d81010b6b58b))
* **review:** find the topic rubric an older run names as a skill ([46c7da1](https://github.com/gurinderu/craft/commit/46c7da12b6ab06860567e1dfc07f5afbe05f1b2a))

## [0.71.2](https://github.com/gurinderu/craft/compare/v0.71.1...v0.71.2) (2026-12-27)


### Bug Fixes

* fail closed on empty titles, merged same-tool priors, and clippy package placement ([12b45a9](https://github.com/gurinderu/craft/commit/12b45a96821e52e5c84e08ecc6745579bbfc3e1c))
* fail loud on malformed CLI --prior-decisions and retire clean deterministic gate tool priors ([93b01ef](https://github.com/gurinderu/craft/commit/93b01efcda27b6e870bcce49cb0a101102b737e4))
* **gate:** place a clippy warning by the file it names on disk ([47a3216](https://github.com/gurinderu/craft/commit/47a321662b405ba458924bca5b9d3532e3333032))
* **gate:** place a clippy warning by the workspace root where several files fit ([d60fd38](https://github.com/gurinderu/craft/commit/d60fd38d038c232dfe85dac54a58de9fe949e071))
* **gate:** place a clippy warning named through a symlink on the real file ([deac85e](https://github.com/gurinderu/craft/commit/deac85eeec81cd926dd22002cd5204e1b598ff57))
* **gate:** place a clippy warning named through a symlink on the real file ([75c0075](https://github.com/gurinderu/craft/commit/75c00759d1b9ad98604f51575ac6180f0acb0a8d))
* **gate:** place a clippy warning on the file it names ([ee60165](https://github.com/gurinderu/craft/commit/ee6016590655428e1ad852522ba634540e39de50))
* keep a tool prior that stands for more than one finding or an unplaced warning ([8aa6dc5](https://github.com/gurinderu/craft/commit/8aa6dc55803d86f15a003fc5a7c12185cfefd683))
* keep clippy priors carried and hold a repeat mark to the sites it covers ([6d6cb31](https://github.com/gurinderu/craft/commit/6d6cb31ec730ad01b772584d9c6c9976e3236e71))
* keep every clippy prior while a due clippy run did not finish clean ([165b68b](https://github.com/gurinderu/craft/commit/165b68bf2d8845e3850c183d53d8265557613644))
* resolve exact gate paths and fail closed on merged multi-tool priors ([d4b0532](https://github.com/gurinderu/craft/commit/d4b05320429f8d4507c476b87191295ffb5d0462))
* retire a tool prior its own tool only reported again ([d720b5f](https://github.com/gurinderu/craft/commit/d720b5f26083cc40bffcc59bae65c6039e2777fe))
* **review:** add monotonic residual severity, stagnation signal, and prompt hardening ([ca2269d](https://github.com/gurinderu/craft/commit/ca2269d0d3838fcf6d3e15de16a2e8ac89a4cb46))
* **review:** guard adjudicator severity downgrades with red-team and fix stagnation/prompt findings ([93090e7](https://github.com/gurinderu/craft/commit/93090e75c9ecd9a485ea02dcb0ec1e3ecbbebbcb))
* **review:** guard Critical-&gt;High downgrades, fail closed on dead/invalid red-team, and render effective severity ([2ce81bd](https://github.com/gurinderu/craft/commit/2ce81bd308dc287f217e64422e29875a7bb5cb29))
* **review:** judge a finding again on the same commit until a judgement stands ([f3b2e75](https://github.com/gurinderu/craft/commit/f3b2e75555debd45da16d2c77ace24c76a107b2e))
* **review:** judge an unverified severity lowering again on the same commit ([bc979d1](https://github.com/gurinderu/craft/commit/bc979d18843e6d0ba354fc977b89a4fe30de48ab))
* **review:** keep what is still broken when a severity lowering goes unverified ([3fbdc92](https://github.com/gurinderu/craft/commit/3fbdc924247f067d7b21682f423d8664b49736d6))
* **review:** let a re-review lower a severity and judge a failed judgement again ([316a885](https://github.com/gurinderu/craft/commit/316a8857094973221a4c5cc1ca3f7effc53c02ab))
* **review:** refuse a malformed prior-decisions list and retire fixed tool findings ([2c93717](https://github.com/gurinderu/craft/commit/2c93717e6455ac1f43cd0197b99ddab6b6480439))

## [0.71.1](https://github.com/gurinderu/craft/compare/v0.71.0...v0.71.1) (2026-12-26)


### Bug Fixes

* **agy:** allow recoverable read_file argument errors and classify permission denials first ([b7bd79e](https://github.com/gurinderu/craft/commit/b7bd79e0b4d1ecd45f9cc9a766936818c241b863))
* **agy:** allow recoverable read_file argument errors and classify permission denials first ([db8b2f6](https://github.com/gurinderu/craft/commit/db8b2f6d2f6d354a89be196f6a08a145505d9c56))
* **agy:** narrow host read_file guidance and cover case/precedence in reply tests ([4bb8c16](https://github.com/gurinderu/craft/commit/4bb8c16218ef949bfd146356b393e570902ef97b))
* **gate:** consult CI map when cargo or clippy is missing ([9a9a611](https://github.com/gurinderu/craft/commit/9a9a61187c415da0de6c2a2ed1d9e9ad8728ee51))
* **gate:** consult CI when local Rust gate tools are missing or unbuilt ([a238cfa](https://github.com/gurinderu/craft/commit/a238cfaaa7151c1f582ec88d4e958716750702c4))
* **gate:** gate ci_missing_tests on unix, preserve gh timeout notes, silence mid-call ci_git stops, disable lazy fetch in Git::local ([9853a89](https://github.com/gurinderu/craft/commit/9853a894fc87bde16edbb2459812d23de7630b0d))
* **gate:** guard CI fallback on unstartable cargo and &gt;6-crate audits ([e51ad51](https://github.com/gurinderu/craft/commit/e51ad5126a07ef78f26e08761dc213604c178b70))
* **gate:** guard ci::from_ci on cancel/budget and devshell stops ([a051211](https://github.com/gurinderu/craft/commit/a0512119af3085f391684878f6920772ff1d90ea))
* **gate:** route ci::from_ci git reads through Cancel-aware Git::local and handle devshell probe stops ([dfd021f](https://github.com/gurinderu/craft/commit/dfd021f1777b4d5363ea69cf9d1223b36bd26f3b))
* **rereview:** address round 1 review findings for clearing unverified priors ([644c7ed](https://github.com/gurinderu/craft/commit/644c7eda597a2484c865ed53a55baf28fd843e47))
* **rereview:** drop verifyOwed wedge, preserve non-unverified dropped rows, and stamp routedSkip on stopped depth-skipped findings ([978c978](https://github.com/gurinderu/craft/commit/978c97878e3711d93badcfa622d89702de943e5a))
* **rereview:** exact finalized rank, panel strength, and stored-host dominance in route_covers ([4fbd0cc](https://github.com/gurinderu/craft/commit/4fbd0cc2e61fdb68ecb0b61971d8cc21f42a13d6))
* **rereview:** exact panel_harm per-claim dominance, strict maintainability, and metric verifier matching in route_covers ([09df102](https://github.com/gurinderu/craft/commit/09df1028c0401c53b9ef9d1189a4438b4af4a3da))
* **rereview:** exact panel_harm vote-union dominance in claims_cover and symmetric keep_dropped ([1bd05f8](https://github.com/gurinderu/craft/commit/1bd05f87593be1d10c8e611dab79c0142c37beb5))
* **rereview:** filter NO_LEVEL, guard split-vote panels, match tool/regression parity, and strip routedSkip on evicted unjudged rows ([a9efa8c](https://github.com/gurinderu/craft/commit/a9efa8c607074522a5b73f04dda731554212b087))
* **rereview:** mark verifyOwed before finalize_in and keep escalated --fresh dropped findings ([86f298a](https://github.com/gurinderu/craft/commit/86f298afb9260fac8f86b2a7ec1f1d8788ddc330))
* **rereview:** never track a verifiable unverified finding onto a less-verifiable prior ([5c32dfb](https://github.com/gurinderu/craft/commit/5c32dfbb7c53718a0310451404a4a656e47ebedb))
* **rereview:** persist pre-verification floors on stops, apply floors in clear/reverify, and honor test-gap holds in route_covers ([e109595](https://github.com/gurinderu/craft/commit/e109595a1debaa83d6aca8d55c0e131ef313f517))
* **rereview:** require routedSkip to clear, guard severity rank in tracker, and strip routedSkip on dropped failed-verify ([34c4d02](https://github.com/gurinderu/craft/commit/34c4d025d8fdd1376e4323b942d638cbf6630105))
* **rereview:** retire stale unverified priors once their lens re-reads cleanly ([cc12b6d](https://github.com/gurinderu/craft/commit/cc12b6dd35d3e103337a385a5ba037a690158257))
* **rereview:** retire stale unverified priors once their lens rescans cleanly ([8422856](https://github.com/gurinderu/craft/commit/8422856a1885c0356bb9abd1d4f9a8c7a8dd4a1e))
* **rereview:** stamp routedSkip on skipped findings and guard ruleless sibling clears ([101e7fc](https://github.com/gurinderu/craft/commit/101e7fc83b372c29112d46e9a1973afbc406fb17))
* **rereview:** strip routedSkip on failed-verifier track/reverify and require routedSkip for light-depth clears ([2b77a3e](https://github.com/gurinderu/craft/commit/2b77a3e7e07a75b72fc85ecf4d91492e5072c6f9))
* **review:** preserve critic lens error and surface notRun in CLI and Claude Code output ([83b28ff](https://github.com/gurinderu/craft/commit/83b28ff93daa78739363ec974d12c267bd9b1056))
* **review:** preserve critic lens error and surface notRun in CLI output ([a63573e](https://github.com/gurinderu/craft/commit/a63573e301e2a7e4fec1046725796db7dd708ca1))
* **review:** simplify claims_cover dominance and match tool-source parity ([5aaeab7](https://github.com/gurinderu/craft/commit/5aaeab74d59469338a904a184e1c6f4386873773))
* **review:** surface notRun in JS verdict driver and dedup against verdict line ([c80d38d](https://github.com/gurinderu/craft/commit/c80d38d1acb469ef087768729fd1371d22be83bf))

## [0.71.0](https://github.com/gurinderu/craft/compare/v0.70.0...v0.71.0) (2026-12-24)


### Features

* **review:** carry a branch's chain of rounds over a rebase ([f3653f9](https://github.com/gurinderu/craft/commit/f3653f9e175f3920d9c142571df8ff4006a88955))
* **review:** carry a branch's chain of rounds over a rebase ([d5b33ad](https://github.com/gurinderu/craft/commit/d5b33ad190ad160d76a2aef98a7958d9fd68332c))
* **review:** judge again only the open findings the fixes could have touched ([94cb7ae](https://github.com/gurinderu/craft/commit/94cb7ae7cdffbf7a8dadb23580375028d7cc2691))


### Bug Fixes

* **pi:** cut a commented page as the same page without the comment ([bddf63c](https://github.com/gurinderu/craft/commit/bddf63ca0aa5a3f8ebe34562e0efff7436d7f291))
* **pi:** end a page after a further &lt;!doctypehtml&gt; on its line ([9cce0e7](https://github.com/gurinderu/craft/commit/9cce0e7db34a1fcb09c12353a753ad5493e067f3))
* **pi:** keep a proxy's page out of a failure and the diagnostic in it ([fb03ba8](https://github.com/gurinderu/craft/commit/fb03ba8122f8bbea6d7bec2aed555c87747ac5c4))
* **review:** ask an unanswered carry-check of the same commit again ([7cd1dfe](https://github.com/gurinderu/craft/commit/7cd1dfeb793bb9a0ec6b674970f15db9adbab19b))
* **review:** file the repeat of a round with nothing to read as a delta ([ca1c862](https://github.com/gurinderu/craft/commit/ca1c86294ab63d08562120bf8905433ed9bec0fb))
* **review:** keep a rule's cover through a round that recalls nothing ([f4e3ea3](https://github.com/gurinderu/craft/commit/f4e3ea3695d4c85417bf78a26ce6232c7676f0e1))
* **review:** keep the whole re-read a lone rebase put off owed ([7ea0d6c](https://github.com/gurinderu/craft/commit/7ea0d6cefd8bb9bdcf3403f7141580889ee6defe))
* **review:** name the base when a delta over another branch is not carried ([e89d03a](https://github.com/gurinderu/craft/commit/e89d03a0ba2db82d72bd52f7964a229e552dce43))
* **review:** name the reason a delta was refused past a red fresh run ([1feea60](https://github.com/gurinderu/craft/commit/1feea609dc53bc93bc270d40ad6ed551956192de))
* **review:** read the whole diff after a lone rebase when more is asked ([60236db](https://github.com/gurinderu/craft/commit/60236db07a1e025f1a0f5d64a4a7b76637a52b77))
* **review:** replay each commit before carrying a chain over a rebase ([1e849f9](https://github.com/gurinderu/craft/commit/1e849f9ba5844a6dee2ace411ac84c307e7e3e45))
* **review:** say why the chain was not carried when a delta is refused ([2a2e7f9](https://github.com/gurinderu/craft/commit/2a2e7f923555bb8c328b25961f3ec3ae69f13e0d))
* **review:** settle a rule's cover only by records the round was to know ([b2f5c19](https://github.com/gurinderu/craft/commit/b2f5c194f7602e70b41d39586df4262ae33dbf0b))
* **review:** settle covers by the records in hand in every round with lenses ([2e176c1](https://github.com/gurinderu/craft/commit/2e176c16a8aa4e2baa275fc9588d5f771ce033b1))

## [0.70.0](https://github.com/gurinderu/craft/compare/v0.69.0...v0.70.0) (2026-12-24)


### Features

* **review:** after an incomplete round, finished lenses read only what changed ([f0c18a6](https://github.com/gurinderu/craft/commit/f0c18a61ad9c355248183574fe65f7fab8cd5b74))


### Bug Fixes

* **review:** after an INCOMPLETE round, send a finished lens only what changed since ([d6a8de8](https://github.com/gurinderu/craft/commit/d6a8de88d0c7f46c865b8cbf99a896842c1d444d))
* **review:** ask again for a graph answer the time cut and nothing kept ([f09fdd8](https://github.com/gurinderu/craft/commit/f09fdd8739aad067ab0c1f5eadae4645c701d6af))
* **review:** ask again only for a graph answer a later run would get ([6429739](https://github.com/gurinderu/craft/commit/64297397c353a17c94eec792a4cad1f16d0d9979))
* **review:** count a finished run that files no round against a kept verdict ([45a8961](https://github.com/gurinderu/craft/commit/45a89611b52fa9f56adaba87a0536ecb0743bfcb))
* **review:** count a graph that left callers unasked as one a round went without ([3aa4c7e](https://github.com/gurinderu/craft/commit/3aa4c7e33617349d636c867025cf314c22a4e5aa))
* **review:** count a red gate of any part of the branch against a kept verdict ([3e14795](https://github.com/gurinderu/craft/commit/3e14795fdc8794531d8e2fb7162e9fcb7da2f8a7))
* **review:** count a round of any part of the branch against a kept verdict ([ac80e09](https://github.com/gurinderu/craft/commit/ac80e094091eaafe48d7bd377043786adda57ab2))
* **review:** count a round without the code graph whatever says there is one ([93ded51](https://github.com/gurinderu/craft/commit/93ded51ce3bb1f0e9e5fff6eed329f5ee978e0da))
* **review:** file a narrowed lens as read from its own round's start ([5c1d0b7](https://github.com/gurinderu/craft/commit/5c1d0b7aef76b3947342fc984ed3a674e2f6e3ac))
* **review:** give at most a Warning in a run that read nothing ([7485a87](https://github.com/gurinderu/craft/commit/7485a87bc51af0c5cfb44e248ac2276804b7e3dc))
* **review:** keep no verdict another round filed beside since it started ([a438ad9](https://github.com/gurinderu/craft/commit/a438ad92b1b774d4a31d073bf9e933d92c7e2d34))
* **review:** keep no verdict of a round without the sources it asked for ([86650e9](https://github.com/gurinderu/craft/commit/86650e9ad7857d8a9a13d9c70a5c1fcc257b85ba))
* **review:** name a file whose path no question can hold as unread by the graph ([2a07982](https://github.com/gurinderu/craft/commit/2a07982e7714d2e24ba93aab20f96457ef1eb35e))
* **review:** read nothing again when nothing changed, and give at most Warning ([59f5050](https://github.com/gurinderu/craft/commit/59f5050aa5b43922ee0687b244e8be3377fd4141))
* **review:** read the gate handed to a run before keeping a verdict ([fe6f640](https://github.com/gurinderu/craft/commit/fe6f64012ee6f1a459dc70139fd37d691011052f))
* **review:** read whole what a rename, a moved tree or the security lens needs ([653dd57](https://github.com/gurinderu/craft/commit/653dd579e37e5a832f851e3ccfa76ed33d719d2b))
* **review:** record a round whose lenses were narrowed as a delta ([ec77cb0](https://github.com/gurinderu/craft/commit/ec77cb0e0c0fc4869a7cd1c5b3613a3e3e2b6d8c))
* **review:** say what the lenses of a narrowed round were sent ([c65ee00](https://github.com/gurinderu/craft/commit/c65ee00407475d553fbda9120f32b54f1752c08a))
* **review:** send a verifier an unjudged finding only a project rule covered ([8989afa](https://github.com/gurinderu/craft/commit/8989afaf0abdfe6673b1ebd12f2b152827f960cb))
* **review:** send no verifier a finding its author set aside ([3db7abc](https://github.com/gurinderu/craft/commit/3db7abcda3b2254d06f54caf24db40da83f69925))
* **review:** show a finished lens the trunk's dropped side and the files that left the range ([59b0323](https://github.com/gurinderu/craft/commit/59b0323dff84ac1cd7ed0c908050db0fddabc054))
* **review:** track no unverified finding on one its author set aside ([2ed72e1](https://github.com/gurinderu/craft/commit/2ed72e1244f142888adbe06816a881a272a52713))
* **run:** keep a 402's cause from reading as a count ([6bd2ccf](https://github.com/gurinderu/craft/commit/6bd2ccfa9236dc6c62fed8ef2e9d4d772268ea63))
* **run:** keep a page's words out of Codex's 429 refusal ([d3e6887](https://github.com/gurinderu/craft/commit/d3e6887127d1d552ea74b987492fa2c8912cb974))
* **run:** pace a 429 whose body is a proxy's page ([87b59f5](https://github.com/gurinderu/craft/commit/87b59f5e60558965d677b0e87e9529752e275e34))
* **run:** read a Codex page that opens with a comment and keep the stop after an unclosed one ([e80af9e](https://github.com/gurinderu/craft/commit/e80af9e18f6583c8e6d1de78da1f878538d0f0f1))
* **run:** read a numbered count with its cause as a count ([845f5e1](https://github.com/gurinderu/craft/commit/845f5e15ead00ba5e7a1ddaa5e836c0bca6465b6))
* **run:** read a Pi or Agy refusal by any words after it, save a count ([2d7c1d9](https://github.com/gurinderu/craft/commit/2d7c1d90561785a6b32ba55035ae4116054912bf))
* **run:** read an &lt;error&gt; document as the provider's answer on every host ([28f1227](https://github.com/gurinderu/craft/commit/28f1227aa2269f76f7fdf89b96a47931e344aa10))
* **run:** read Codex's &lt;error&gt; document past a comment that names &lt;html&gt; ([11ee47c](https://github.com/gurinderu/craft/commit/11ee47ca5adcc0f5de23bfd550217c9dab40328e))
* **run:** read Pi's status before an &lt;error&gt; document ([d9f6096](https://github.com/gurinderu/craft/commit/d9f6096bbf13778219d5df39b9a7d4618a453380))
* **run:** stop on a Codex 402 whose body is an XML error ([f704141](https://github.com/gurinderu/craft/commit/f70414174f679e44774f95aba80233c8048a8553))
* **run:** tell a count from a refusal by one rule ([c25bd1a](https://github.com/gurinderu/craft/commit/c25bd1ac0964e5cd5bc787efe182059a2186c206))
* tell a provider's refusal from a proxy page and from a count ([220e9c7](https://github.com/gurinderu/craft/commit/220e9c7d0acd72469f1c655e3a30ba6fd3476a12))

## [0.69.0](https://github.com/gurinderu/craft/compare/v0.68.0...v0.69.0) (2026-12-23)


### Features

* **agy:** derive verified 3-tier models from agy models catalog ([a891fb0](https://github.com/gurinderu/craft/commit/a891fb07d80c1ccde2938eba5ea38daf25d6ff8d))
* **agy:** derive verified 3-tier models from agy models catalog ([bf182bd](https://github.com/gurinderu/craft/commit/bf182bd8c1307508ad4f108e24ed75c06c1ee93f))
* **opencode:** run dedicated ephemeral opencode serve per direct run ([24f24cc](https://github.com/gurinderu/craft/commit/24f24cc19e5801662b4bf1fba27c93fbec93fb2e))
* **opencode:** run dedicated ephemeral opencode serve per direct run ([f1cf495](https://github.com/gurinderu/craft/commit/f1cf4950650cf2a4e6d522eb20f3e04a31fa07ee))


### Bug Fixes

* **agy:** allow per-run prepared external source dirs via strict allowlist ([#754](https://github.com/gurinderu/craft/issues/754)) ([7cbe0c0](https://github.com/gurinderu/craft/commit/7cbe0c0a9c40150fbb9330e7e550d1e1ba4b8a65))
* **agy:** allow reading trusted per-run consumers.json without exposing run dir ([#750](https://github.com/gurinderu/craft/issues/750)) ([5ea086a](https://github.com/gurinderu/craft/commit/5ea086a8681307d4cc428604815a3d3e12a64951))
* **agy:** handle stop signal across agy models lookup in review, audit and triage ([8d27a28](https://github.com/gurinderu/craft/commit/8d27a28e0038ff4495bfc4adce46acb124279423))
* **agy:** isolate agy models lookup, tighten tiering and preflight scope ([583ca49](https://github.com/gurinderu/craft/commit/583ca49559106ab31b64f7ad88013fecff049ef8))
* **cli:** make native attempt ledger crash-durable before spawn ([#752](https://github.com/gurinderu/craft/issues/752)) ([6d13cc4](https://github.com/gurinderu/craft/commit/6d13cc4c7e0a4dcf248993538c67c3f87fe0b272))
* **cli:** persist preflight degraded notes before dispatch and replay on resume ([#751](https://github.com/gurinderu/craft/issues/751)) ([7967f9c](https://github.com/gurinderu/craft/commit/7967f9cf4afa9495ec5df2700ac757f22af99bd7))
* **hooks:** no frozen hook text pairs fresh with a delta re-review ([e3d0606](https://github.com/gurinderu/craft/commit/e3d060681b5eabdcb2e9167f0e0d88de0290f714))
* **hooks:** no frozen hook text pairs fresh with a delta re-review ([11aea8a](https://github.com/gurinderu/craft/commit/11aea8a16c05c6a86028f9412cbdd00d5ffc8b75))
* **opencode:** harden ephemeral server startup, signals, redaction, and tests ([78c6fda](https://github.com/gurinderu/craft/commit/78c6fdaa97928410715a71f700f6aab3b8d243a3))
* **review:** forbid class JSON field and enforce rubricRead on specialty lenses ([#753](https://github.com/gurinderu/craft/issues/753)) ([2d52763](https://github.com/gurinderu/craft/commit/2d527631bd0d9a4b6d2598e6cd10fd3253c3e9fb))
* **review:** keep a restart marker's names past a round filed after it ([0253e75](https://github.com/gurinderu/craft/commit/0253e7584bac038f5e61455d0ac059ad0fd568be))
* **review:** keep every name a red fresh run held on its restart marker ([c0f9aa7](https://github.com/gurinderu/craft/commit/c0f9aa7a87fe52ae4b180bef8597d1424c6c67bb))
* **review:** keep the depth asked for fullEvery 1, an explicit whole re-read ([440872f](https://github.com/gurinderu/craft/commit/440872f7648026d7d25879233d00b0192ce33ba0))
* **review:** keep the names of off-history findings across fresh runs and red gates ([8bc3fa4](https://github.com/gurinderu/craft/commit/8bc3fa48853fd3c3857ce7f0a23b068d5ee78fa2))
* **review:** lower a periodic round only when HEAD moved since the prior round ([c034b03](https://github.com/gurinderu/craft/commit/c034b03c81bc35441886d84fec9b875f9fd6a8cb))
* **review:** lower a periodic round only when it re-reads a finished round's change ([b3cb5fd](https://github.com/gurinderu/craft/commit/b3cb5fd4a529ba24e0d598b8dfe8a740b2c306b7))
* **review:** name a newer round a rewrite left past a restart marker ([d55bea7](https://github.com/gurinderu/craft/commit/d55bea775c9ea33b8af120c23de4171d6c67dfa3))
* **review:** name a round filed after a restart marker though it started before ([b54bcc2](https://github.com/gurinderu/craft/commit/b54bcc202c97ac2659f9eed0cb7246735d4fc0b3))
* **review:** name every kept round from its own record, once a report ([85b88cb](https://github.com/gurinderu/craft/commit/85b88cb8c21b39c2834dbb89b5470ea4db4b00fc))
* **review:** name every round off HEAD's history filed after a restart marker ([7514e2d](https://github.com/gurinderu/craft/commit/7514e2d3bcaf47e32e5b80ed5df27d75d915b3bf))
* **review:** name off-history findings for fresh runs and across incomplete links ([c5704ca](https://github.com/gurinderu/craft/commit/c5704ca2e8de24b7bc11f59103a9edee5cbbbc1e))
* **review:** name the open findings a rebase or a fresh run leaves behind ([f687bfe](https://github.com/gurinderu/craft/commit/f687bfed36e33a73703fa3cdbd6a1020af7971f6))
* **review:** name the open findings of a round a rebase left off HEAD's history ([e49da35](https://github.com/gurinderu/craft/commit/e49da35d70be73a4c8c5322345de64a1778fea3e))
* **review:** run the periodic re-read of a branch's chain at light depth ([1a3f962](https://github.com/gurinderu/craft/commit/1a3f962ff50b96cbd6e6900fcb95078a6e192b8d))
* **review:** run the periodic re-read of a branch's chain at light depth ([5988aad](https://github.com/gurinderu/craft/commit/5988aad9a6666e48e963b3d993450c6bb32129f0))
* **review:** say a joined chain does not carry the rounds it names ([abd2c5b](https://github.com/gurinderu/craft/commit/abd2c5ba8fd2db3de3d94d1de1c5d4ee6ed48148))
* **review:** write round.json atomically and preserve priors on finished INCOMPLETE rounds ([#749](https://github.com/gurinderu/craft/issues/749)) ([8c275df](https://github.com/gurinderu/craft/commit/8c275df77c0ed93463ad24dc94994a917c601afa))
* **skills:** keep a re-review across a trunk merge a chained light delta ([d14e68d](https://github.com/gurinderu/craft/commit/d14e68dfbe9fba2d56592da50fa8a674816df8ad))
* **skills:** keep a re-review across a trunk merge a chained light delta ([8dd24f0](https://github.com/gurinderu/craft/commit/8dd24f03476585be0576521ef8f231238c05ad56))
* **skills:** tell a trunk merge apart as the binary does before a re-review ([85d6446](https://github.com/gurinderu/craft/commit/85d64463bf829ca3eb20427c9fc7845a351423c8))

## [0.68.0](https://github.com/gurinderu/craft/compare/v0.67.0...v0.68.0) (2026-12-19)


### Features

* **agy:** run review, triage and audit through agy and ship a local plugin ([473bbdc](https://github.com/gurinderu/craft/commit/473bbdc2e6ae32e1d87a29527dbfd894333d3b0f))
* file what a round's lenses read and measure what a narrowing round would skip ([8984b8a](https://github.com/gurinderu/craft/commit/8984b8a957874d0ac60906c43e1536528fd06a31))
* hold a test-strength finding at correct code at Low ([e32dfdc](https://github.com/gurinderu/craft/commit/e32dfdc64ca97f8baf5a02669d4e1e11c129a29b))
* hold a test-strength finding at correct code at Low ([9aba34b](https://github.com/gurinderu/craft/commit/9aba34b64f2ff320780fe3f5ed3226e653bfbdb1))
* keep a carry-check reopened prior's file out of the shadow ([3a0a568](https://github.com/gurinderu/craft/commit/3a0a568b1d595e13ad2715f8ebf80a9c322d0b08))
* keep a finding naming a security or data-loss harm out of the hold ([eefbd36](https://github.com/gurinderu/craft/commit/eefbd3696ccc080c5a13a1167d5e8859dfd2fe0e))
* keep a security or data-loss harm and say the promise floor yields to the hold ([d974ba9](https://github.com/gurinderu/craft/commit/d974ba95f4ad8844d00c583d31a450877053a1a8))
* keep the code graph's answer per head so repeat reviews agree ([cdd1718](https://github.com/gurinderu/craft/commit/cdd1718b9107b271a22f24e680cf93b877177b8f))
* mark each skill's delivery and gate the marks ([bcb6584](https://github.com/gurinderu/craft/commit/bcb65842064a2dfac826a10b0f6969f17b0d6384))
* narrow the shadow only on a whole, same-range read ([025a0b8](https://github.com/gurinderu/craft/commit/025a0b838044a94f5eabd9bef0563a8b85127dbb))
* **opencode:** derive tiered models without #high and cap review-task turns ([dcca3fe](https://github.com/gurinderu/craft/commit/dcca3fed2fcb00f2a4f55f103636f724b1d55140))
* **opencode:** derive tiered models without #high and cap review-task turns ([9071ba5](https://github.com/gurinderu/craft/commit/9071ba5d2a07b318dba4c35371d81135c0b95104))
* read the shadow's range from where the lenses' diff started ([3d300a3](https://github.com/gurinderu/craft/commit/3d300a3daa7786f6a4ee0342fee003610eaffe61))
* **review:** reuse code-graph consumer answers per head across runs ([f140565](https://github.com/gurinderu/craft/commit/f1405656b93ebd30fbd04da0103af2c5785b00cc))
* **review:** share cacheable prompt prefix and inline core rubrics ([e2eb34f](https://github.com/gurinderu/craft/commit/e2eb34fd57a9eb3c1951b3ae64c3ea73ce4b7869))
* **review:** shared cacheable prompt prefix and inlined rubrics ([377a7e9](https://github.com/gurinderu/craft/commit/377a7e9cd5880cd22295b5bbb731a09909c44e37))
* run review, triage and audit through agy and ship a local plugin ([3e3c980](https://github.com/gurinderu/craft/commit/3e3c980997c42176329b827234bc23f4d872d5a9))
* shadow read ledger — record which file reads a same-head repeat could skip ([37243d3](https://github.com/gurinderu/craft/commit/37243d3beb44d265dae927aceb1d07a5ed50c42c))
* **xtask:** mark each skill by its delivery and hold the review's skills in it ([5219966](https://github.com/gurinderu/craft/commit/5219966bb0875ff8aa141b84f72795fa11451aaf))


### Bug Fixes

* a plugin prefix names a skill only where no name runs into it ([8f95369](https://github.com/gurinderu/craft/commit/8f95369c0d0386a9d766f33278e517641c17ab7f))
* a reopened finding keeps its own fields ([9ec9dc7](https://github.com/gurinderu/craft/commit/9ec9dc755fbb0ce719f5a25f8c5466936de6780f))
* a run directory a deferred record prices by its own cost lends its ledger to none ([1b6e999](https://github.com/gurinderu/craft/commit/1b6e999de9abd53d85fc1ae862dfd04a4a3e2ee9))
* a stopped triage or audit record names its run directory for retro ([dc61b55](https://github.com/gurinderu/craft/commit/dc61b55a03f6c254e70ea11a146301e0b2dcebb8))
* a stopped triage or audit says one reason, one hint and its record once ([9f3ce13](https://github.com/gurinderu/craft/commit/9f3ce138436c61f8b26a0867cac6db35bbc1ef61))
* a task event the breaking stream never wrote fails its dispatch at once ([aef778e](https://github.com/gurinderu/craft/commit/aef778e12f56cb5745477d4b3be3c14931b3bf69))
* **agy:** abort unauthenticated hangs and allow read-only git inspection ([bb438fc](https://github.com/gurinderu/craft/commit/bb438fc18d777b0655535129e89aebe269fda43f))
* **agy:** handle colon-qualified models, HTTP status prefixes, CDPATH, and channel cleanup ([ff38e4d](https://github.com/gurinderu/craft/commit/ff38e4d124eb67f243cde4a155005e8687e2a89c))
* **agy:** harden proxy page filtering, notice redaction, and model-name masking ([97fa3b0](https://github.com/gurinderu/craft/commit/97fa3b07b1cf47aa3faabc62bf586530ca87f8f1))
* **agy:** simplify LoginWatch, fix uncached usage math, and allow recovered missing-file reads ([8c8f264](https://github.com/gurinderu/craft/commit/8c8f26416b540c7dd8b21093da813828dce200ea))
* **agy:** tighten login prompt watcher, sandbox command(*), and HTTP diagnostics ([a8f32b9](https://github.com/gurinderu/craft/commit/a8f32b9752962b294604089efe765c50814a7717))
* an older copy of a re-filed run holds no run directory ([7086f74](https://github.com/gurinderu/craft/commit/7086f748dd1590703208665beff2917d33c26678))
* an older finished record priced by its own cost holds its run directory ([47276eb](https://github.com/gurinderu/craft/commit/47276ebbc96c7beeda8864a6abf141d77c8b7881))
* anchor agy builds and keep publication success through cleanup ([e823c85](https://github.com/gurinderu/craft/commit/e823c85e444ee8b9792b72c9b87fb1399a663cb2))
* answer a driven resume of a triage other judges finished by its status, with its plan ([d420f3c](https://github.com/gurinderu/craft/commit/d420f3cf8ceb1a5cef8eb09b4e4d2cc8884ba20c))
* apply a prior decision whatever its reason's length, and carry a long reason cut in the mark it leaves ([73b998d](https://github.com/gurinderu/craft/commit/73b998d1d971edca4aa34512fbbd34b58a402eb6))
* apply a prior decision whatever its reason's length, and guard cut reasons in lenses ([366be2b](https://github.com/gurinderu/craft/commit/366be2b3e5bffd007a00be7f44a84ad8bed97e47))
* apply a prior decision whatever its title's length, and leave findings past the memory judge's bound raised ([deda214](https://github.com/gurinderu/craft/commit/deda2147ae44e3d7177cbecb05fb85f1a8ac67f7))
* apply long memory titles whole and set nothing aside past the judge's bound ([87a62f4](https://github.com/gurinderu/craft/commit/87a62f4d8b2d7562634b5ecb76e7a3a064028f51))
* ask OpenCode its default model on a private server, never the background service ([18e5e1d](https://github.com/gurinderu/craft/commit/18e5e1dda203d27e9ed76dc9727a648f0e1177de))
* ask OpenCode what it is exactly as its tasks are run ([b720373](https://github.com/gurinderu/craft/commit/b72037360fe40bd1ce3bf3049f65aaf73f72d3bf))
* ask the host what it is only once a run is past its refusals ([d98acf4](https://github.com/gurinderu/craft/commit/d98acf4bd6b37fcccfce4b1eac551b3cdef36d09))
* bound agy streams and distinguish tool refusals from permission updates ([a7de9bb](https://github.com/gurinderu/craft/commit/a7de9bbea73d45c75f5790299febec0b8dce9c92))
* brief the shadow by every input of a lens's prompt, keep reads after fixes ([81e5015](https://github.com/gurinderu/craft/commit/81e50158c9d6f1fc73b57f16132722c371d2e785))
* brief the shadow by its sources, not by this run's model text ([962ff9a](https://github.com/gurinderu/craft/commit/962ff9a4c7ead039f9364e8fb5312a22453c2aea))
* check cancel before creating lock dirs or trying locks, and cover lock and suffix cases ([aec138e](https://github.com/gurinderu/craft/commit/aec138e298106dd5ffb3bd641804d3558ee44d94))
* close six small risks: stop wording, retro ledger ownership, quoted dev shell, grace kill, test PID hygiene, lost delegate events ([1b6535d](https://github.com/gurinderu/craft/commit/1b6535d80e9586bd5c10ae990ee9e17dfee9d74b))
* count a failed task's answered attempts, and none from a ledger that does not read ([4438470](https://github.com/gurinderu/craft/commit/4438470c4d13f387419f55773bc581c93cbc33ee))
* count only a sibling's carried prior row apart, once each ([b20db6a](https://github.com/gurinderu/craft/commit/b20db6a1a256bb2e847c5cbaec48383a177b20fc))
* distinguish agy tool notices from standalone provider errors ([05922f9](https://github.com/gurinderu/craft/commit/05922f9dea69f2b0c94511d6e308efbbb9f02676))
* distinguish agy tool targets from refusals and preserve host diagnostics ([e9cc3e6](https://github.com/gurinderu/craft/commit/e9cc3e6a24277212edd4babd3e0c87d52a243895))
* distinguish pi and agy request counts from independent provider refusals ([443e6d0](https://github.com/gurinderu/craft/commit/443e6d09ba46931f7bd95f11687c53d8e0fb1e42))
* distinguish request counts from refusals and filter Pi proxy diagnostics ([049e548](https://github.com/gurinderu/craft/commit/049e548beb41859f0710730d3b7aa7058ad93322))
* drop a finding's mark against a record from its ledger row, as main does ([b078f9f](https://github.com/gurinderu/craft/commit/b078f9f1bfeb5527a627ca9be67cf9a0c0ffc9f7))
* fail a resumed triage judge this binary does not build, and refuse ending again a run it cannot ([6398ca4](https://github.com/gurinderu/craft/commit/6398ca4f358848e9f5317c805dbdf49f96f0b13b))
* filter agy proxy pages before notices and read independent refusal lines ([fad74cf](https://github.com/gurinderu/craft/commit/fad74cfe8f7f1c8602bf28135bb7dc37fb937b90))
* filter agy proxy pages before vetoing success and preserve request refusals ([4440f5c](https://github.com/gurinderu/craft/commit/4440f5cce6370b1c2f83430191850e05abc99422))
* fold a review answer's stop note to one line ([ab047a8](https://github.com/gurinderu/craft/commit/ab047a8d6263c73c1f276620dcbcb106092e5f96))
* fold the worktree line and bound a plugin prefix by any name character ([35b4542](https://github.com/gurinderu/craft/commit/35b4542e5a26fb7ad6167d6dd8d826589138093f))
* guard project memory, preserve PR refs and clean failed agy packages ([abc844c](https://github.com/gurinderu/craft/commit/abc844ca90ee2cecc96e9f24e306df7a919a162d))
* hand the memory judges a record's title whole, and judge none too long to hand whole ([64ed45e](https://github.com/gurinderu/craft/commit/64ed45eb1942a005983340a4517a5594dfae81c2))
* judge the shadow's memory by one rule over store ids, and know where each task ran ([bbe49d0](https://github.com/gurinderu/craft/commit/bbe49d023ee3ec6d8beec0730cd81df57bc8df6a))
* keep a finding raised this round against a record out of a prior, and mark a kept prior against its own record ([bd48301](https://github.com/gurinderu/craft/commit/bd48301dd2e1f14477c530cca3dfab390d55d932))
* keep a missing test folded in as an exact copy out of the hold ([6dc1a50](https://github.com/gurinderu/craft/commit/6dc1a5073b55f1b02c786444561739d3d2c4a48f))
* keep a missing test merged into a finding out of the hold, and say the hold in the rule texts ([8bf11e7](https://github.com/gurinderu/craft/commit/8bf11e7528cb071dff332804801a861702b0caa0))
* keep a reopened prior's profile and its lens's word against a record, and never write a row's own key twice ([ef82f27](https://github.com/gurinderu/craft/commit/ef82f275d03571ba60299da2a0b2df904b2aa511))
* keep a shadow read for memory out of force, edited records, agent models and a consumers list built otherwise ([0a8bd66](https://github.com/gurinderu/craft/commit/0a8bd66a3d1b964b42959f972a0cbdf23bee0e32))
* keep agy permission waivers local to each request ([0347803](https://github.com/gurinderu/craft/commit/03478030e62b8ba1f698ca018d2d63f9276a1162))
* keep every field of a finding on its ledger row so a reopened finding keeps its harm and test gap ([fdfa1ac](https://github.com/gurinderu/craft/commit/fdfa1acc3b0437f47a5e3318c7ef8c0f3b8a972f))
* keep every shadow read when a round's memory recall did not read the store ([23f7e70](https://github.com/gurinderu/craft/commit/23f7e700a3d02c268b57fb104a6601010fae6b63))
* keep no graph answer a busy index, an unread recheck or a moved checkout cut ([f2e1be8](https://github.com/gurinderu/craft/commit/f2e1be8c7c4f466fa5df490cc96417ca29edaa2e))
* keep raw agy approval diagnostics out of successful task failures ([17ea3ce](https://github.com/gurinderu/craft/commit/17ea3ce418e663d0b538f00e3adfcda2700e328d))
* kill what an identity ask started, ask where tasks run, key sibling priors by project ([9bf0334](https://github.com/gurinderu/craft/commit/9bf0334fdc150980a7a3509cc124a5c8f2d19a81))
* know a read by what was asked of which host, and memory by what moved ([950c9db](https://github.com/gurinderu/craft/commit/950c9db8d48656b62788b54e35a825190462aa8f))
* leave the run's line correction off a ledger row, and name the question a lens's record mark waits on ([2104f4e](https://github.com/gurinderu/craft/commit/2104f4e7f4ec35b3c9e3c59cd7f2c14012cf39c0))
* leave the run's own marks off a ledger row and off the finding it reopens ([00aa122](https://github.com/gurinderu/craft/commit/00aa122738cabee1c74f457551b16ef5fe1370e6))
* lens prompts no longer contradict their rubric, and every task sees its time limit ([f06ca9a](https://github.com/gurinderu/craft/commit/f06ca9af92dc8766847f07d1466948d05e7e5877))
* let a carried mark against a record spare a prior only from that record ([b805b6f](https://github.com/gurinderu/craft/commit/b805b6f4807731dab11163d8100260feb1157e2b))
* let no lens set a finding aside on a reason it saw cut, and pin UTF-16 cutting over multibyte prefixes ([c48f55c](https://github.com/gurinderu/craft/commit/c48f55cd82ec9623e9d42690ef50e82eb9e866c3))
* let no lens set a finding aside on a title it saw cut, and name every rule too long to judge ([4d7af98](https://github.com/gurinderu/craft/commit/4d7af986ba53c31c2e43f6fbbddde4a2dff04ac8))
* name a cut tool finding once, say an asked pair still matches by title, and move the cut pairs to their own module ([761254f](https://github.com/gurinderu/craft/commit/761254fbd53157ff2b9cbfa7355fb6cfee703228))
* name a review's run directory once, however it was spelled ([7470dba](https://github.com/gurinderu/craft/commit/7470dba09faa358299384dea56d46fd65484887e))
* name no release when a finished triage cannot be ended again, and say which judges a resume compares ([424a0f3](https://github.com/gurinderu/craft/commit/424a0f3080b9e6523d7b8e7d575b6ced0fdc24cf))
* name the answering models of the one attempt answered since a task's last ask ([1f7467b](https://github.com/gurinderu/craft/commit/1f7467ba8a7ce2f8fd68a71a56b9c19ad9c4705e))
* name the answering models only of the one attempt whose answer was taken ([55b79b4](https://github.com/gurinderu/craft/commit/55b79b47338c68958835a34f54851deb8c15916d))
* narrow the shadow only at one head and range, by the same models ([444707e](https://github.com/gurinderu/craft/commit/444707ecf8f83a470f3ca4b6519c13e537528511))
* never hold a missing test at Low ([790aca5](https://github.com/gurinderu/craft/commit/790aca512f39ba976036a6c8100f922d07b64cff))
* one fold rule decides the record a run counts, and each run directory's ledger owner by identity over the whole store ([35ea608](https://github.com/gurinderu/craft/commit/35ea6089dd46f5f6567b41a6a771a9b74d577537))
* one-line stop notes, visible refusal paths, one run directory however spelled ([617e405](https://github.com/gurinderu/craft/commit/617e405cbec78523d241f2f40ef2ebde1aebcff0))
* **opencode:** eliminate ReDoS nested quantifier in CANONICAL_TAIL ([fc3529b](https://github.com/gurinderu/craft/commit/fc3529b6ae7d5c001e28ce8fed0331e14d1b88e8))
* **opencode:** tighten model sibling selection, turn-cap matching, and host validation ([2eaee2f](https://github.com/gurinderu/craft/commit/2eaee2f72a4db4648ae5742e4c9e37fa03d1d8dd))
* pair siblings only under one prior directory, keep an agent's unreadable model unknown ([eb1d828](https://github.com/gurinderu/craft/commit/eb1d828a09248bf6beac68636a39c59b66be5541))
* **pi:** count only the model's own words and keep unclosed answer blocks beside quoted HTML ([cb6e13b](https://github.com/gurinderu/craft/commit/cb6e13b31c099fa568357709d7ef10d6783c61c9))
* **pi:** filter quoted first body lines and escaped script nests in proxy pages ([2f0e104](https://github.com/gurinderu/craft/commit/2f0e10470a0a18086fc0371514f0ca53b82927c8))
* **pi:** isolate proxy error pages from Pi answers and diagnostics ([0085afe](https://github.com/gurinderu/craft/commit/0085afe30e1c6f878428947f1af37cac27959869))
* **pi:** keep model answers around quoted HTML and close remaining page leaks ([91dd2cc](https://github.com/gurinderu/craft/commit/91dd2cc3de9c7b7d9561a6f01abe4ad7fac327d4))
* **pi:** keep replies and refusals around proxy pages with CR, comments, body text and foreign markup ([ffa0c8b](https://github.com/gurinderu/craft/commit/ffa0c8baae0755daebfba85e0814844b919fd0a7))
* **pi:** read decoded assistant text with a single page-or-answer rule ([d46ece0](https://github.com/gurinderu/craft/commit/d46ece0fd639b696b57bda8755dcc16f2269a039))
* **pi:** require a parsed answer object and catch same-line status+HTML openings ([2e6f35b](https://github.com/gurinderu/craft/commit/2e6f35b154744108de344a47ad0c9f1fb9219b6e))
* **pi:** restrict comment header suppression to valid comment boundaries ([8d2babb](https://github.com/gurinderu/craft/commit/8d2babbc1178663033b73b77e49878ad9429642a))
* **pi:** scan leading HTML comments forward before proxy pages ([411ae9b](https://github.com/gurinderu/craft/commit/411ae9bebaeed713141299070bd4cef66c874094))
* **pi:** separate real and speculative comment state and check opens_after per comment ([949c6d0](https://github.com/gurinderu/craft/commit/949c6d016850bc1e4e1b954247008faf5a1f62ca))
* **pi:** track lexical comment state across headers, closing lines, and chain opens ([43b073a](https://github.com/gurinderu/craft/commit/43b073a2b99ae470962730762381d2fe276a2d69))
* **pi:** track proxy comment and standalone prefixes in linear time ([7bda40e](https://github.com/gurinderu/craft/commit/7bda40e7add4b3d3c7621f6dd3e69dff3d26965c))
* **pi:** trim trailing space on opening status lines and update MAP.md ([bd38d71](https://github.com/gurinderu/craft/commit/bd38d712fe9dfe354204463aaf408224c24c0e86))
* **pi:** unify proxy comment shielding and body tracking in Prefix ([e0f9553](https://github.com/gurinderu/craft/commit/e0f955326e0f75dcb474fc1f73283d6271de16d5))
* **pi:** walk all line markers for comment and page boundaries ([a37953f](https://github.com/gurinderu/craft/commit/a37953f49c0e4e9712490bf1577cd40cced99f89))
* preserve agy cleanup on shell diagnostic failures ([a45f92e](https://github.com/gurinderu/craft/commit/a45f92e35f9b4ba1d1c3f4f9a53f5c856f15dc00))
* preserve pi answers and error events after proxy pages ([1504ff1](https://github.com/gurinderu/craft/commit/1504ff1cff0bec07590185e48bed5f1b4e03d0a6))
* publish completed agy packages without replacement and group triage by reviewed SHA ([bb5ec9f](https://github.com/gurinderu/craft/commit/bb5ec9f13ea18f6cbda767cd9534cbd067950188))
* read a triage memory judge's answer only for the prompt it answered, and pin the judge's title bound ([c75721c](https://github.com/gurinderu/craft/commit/c75721c636f2dfa5a89fdd6caed03aa3fd58e38b))
* read and file a run directory as the system reaches it, never folding .. past a link ([23cf687](https://github.com/gurinderu/craft/commit/23cf68724c510acedb93980a86269abf56b50668))
* redact agy notices in result errors and preserve separate host diagnostics ([504d651](https://github.com/gurinderu/craft/commit/504d65149ad86ad78dcfac7e11df6f8a8cf4f148))
* reject JSON embedded in Pi proxy pages on successful exit ([13e847a](https://github.com/gurinderu/craft/commit/13e847a34d1aeed2390bd8464cbe1cbca4f8520c))
* resolve a run directory in a loop, and test a missing one under a directory of the test's own ([e823d8d](https://github.com/gurinderu/craft/commit/e823d8d101fbe039ca5c20f8a3d0a9649532ddb3))
* retain the agy stage identity and clean up even when diagnostics fail ([3a96702](https://github.com/gurinderu/craft/commit/3a96702ba5276d3194a57fb078960ddee7f929fa))
* retro decides whose a run directory's ledger is over the whole store before any filter ([e2655dd](https://github.com/gurinderu/craft/commit/e2655dd2f0f716ae6535280053f19f5825c3e234))
* retro lends a run directory's ledger to no record when one names it with its own cost ([9795f0c](https://github.com/gurinderu/craft/commit/9795f0c987a915456086975eda50b9911c928add))
* **review:** a dropped finding counts as found again only by its words or its site ([76b8877](https://github.com/gurinderu/craft/commit/76b8877e7568dbc614e5f8b2dabe3bc8310b3cf8))
* **review:** a dropped finding is found again only in its words, never across a tool's lints ([175c262](https://github.com/gurinderu/craft/commit/175c262fe0e19465310d5e3d68d580b36ca320d7))
* **review:** a stopped round's link holds each finding once, no stale note, and what a fresh run dropped ([671c984](https://github.com/gurinderu/craft/commit/671c98404d7ca1b50c7abc5ae220aa4dd86ad40c))
* **review:** a stopped round's link leaves a reopened or re-found finding once ([de0958d](https://github.com/gurinderu/craft/commit/de0958dd984f15e1a76408f13f548e6ec5164eff))
* **review:** an incomplete link keeps the memory's set-asides; a failed link is said apart ([809a831](https://github.com/gurinderu/craft/commit/809a831fe6434673f2b9436440a172f84b60882a))
* **review:** an incomplete round's link keeps its own findings and its true start ([c254ded](https://github.com/gurinderu/craft/commit/c254dedcee333d637074c11b8dab528e0998aa7d))
* **review:** block intent-unmet raise on narrow edge cases and test gaps ([045d4c5](https://github.com/gurinderu/craft/commit/045d4c5ca63e95c76758ef0ef7f8873ce9b94cd0))
* **review:** block intent-unmet raise on narrow edge cases and test gaps ([6ae0915](https://github.com/gurinderu/craft/commit/6ae0915a4307b0f7e31dee6f8462897d925a6143))
* **review:** bound rubric fence parsing, enforce installed_only, and fix pipe deadlock ([4d4df75](https://github.com/gurinderu/craft/commit/4d4df75f04173741271ed178f02084703a0b4641))
* **review:** close round-chaining, rescan scope, sanitization, and unlinked review findings ([d731be3](https://github.com/gurinderu/craft/commit/d731be329719075f294af96690c2d21e91680bd4))
* **review:** close self-review findings in marker collapse, delta scope, and carry_from fail-closed ([4c14ddc](https://github.com/gurinderu/craft/commit/4c14ddc193b205b6f9cec1bb2c4a34e3883d3017))
* **review:** drop @{upstream} from is_current_branch and verify symbolic_full_name ([c4ed4af](https://github.com/gurinderu/craft/commit/c4ed4af859d8f9eeb5c17fe5991909c40940f1a2))
* **review:** fix scope widening, marker sanitization, carry_from fail-closed, and fold_base errors ([3fe343e](https://github.com/gurinderu/craft/commit/3fe343ecadf19142da78cd4097b82f7868c920ad))
* **review:** handle trailing (reopened:, preserve read_from, and separate branch-ref vs narrow delta bases ([8ce2574](https://github.com/gurinderu/craft/commit/8ce25749e308213c4e0a044c13416c5567b34250))
* **review:** harden incomplete round chaining, rescan scope, sanitization, and unlinked reporting ([d4ff5a0](https://github.com/gurinderu/craft/commit/d4ff5a06d4c5e7a15a34c131e1cb9558a16b51d1))
* **review:** harden skill scanning, adjudicator rules, negative-space catalog, and fence defanging ([d661808](https://github.com/gurinderu/craft/commit/d661808c4bebdbcd769a8436edd374adb4b9a402))
* **review:** keep a branch's open findings between review rounds ([f980760](https://github.com/gurinderu/craft/commit/f9807606996f68d529ca13f802a2d33cb2b418af))
* **review:** leave no round-link note for a run state that does not load ([a8e30bd](https://github.com/gurinderu/craft/commit/a8e30bd907cfefcee922b3f40048af1e0c4c4557))
* **review:** pass wire needsSkills, expand untrusted boundaries, and complete adjudicator review-rules ([2dfbbfc](https://github.com/gurinderu/craft/commit/2dfbbfc85bb1b92022c39e4a3b7da163d2fa7716))
* **review:** preserve and surface carried findings across review rounds ([2fac3bc](https://github.com/gurinderu/craft/commit/2fac3bc4a28bced9cb38f2fd78932303459cd18b))
* **review:** require narrowEdgeCase in verdict schemas and tighten test-gap raise ([3df0627](https://github.com/gurinderu/craft/commit/3df06277c133001c8955d18871014e12e2a125bf))
* **review:** scope ruleJudge Low/Info skip to review post-verification pass ([a15e7d1](https://github.com/gurinderu/craft/commit/a15e7d1e6a54de8863269991c9d00259e1bf8db6))
* **review:** strip repeated colons in (reopened:, pass narrow_delta to rereview::scope, and recognize current-branch remotes ([6754b74](https://github.com/gurinderu/craft/commit/6754b74740c60cba527af48d071852201db93e08))
* **review:** write an incomplete round link in a format older binaries skip ([ceb7da1](https://github.com/gurinderu/craft/commit/ceb7da1b2a0ef9775844e9222c9ac943d119a8a3))
* runs stats and the parts fold re-filed copies and held parts by the one time order ([f0096c4](https://github.com/gurinderu/craft/commit/f0096c4bdd4db9f4b59d59df3ad60f7626a0daaa))
* say the identity ask may start OpenCode's service, and note no host on a stopped ask ([626df41](https://github.com/gurinderu/craft/commit/626df412762f3eb5c39a31bbf72f00bc5c3c9a9a))
* say what the read ledger counts of each task left unanswered ([18d86fa](https://github.com/gurinderu/craft/commit/18d86fa69b5947827af2e85ff6918812e3dc2cb8))
* separate coordinated agy notices and redact them on failed exits ([c861e36](https://github.com/gurinderu/craft/commit/c861e3636998f61b3a8c45bd66dc86d03d88dd78))
* separate provider status from counts and proxy pages in model probes ([75077ab](https://github.com/gurinderu/craft/commit/75077ab04069828e771b012d290d80be0a719956))
* separate proxy response bodies and headers from host diagnostics ([8e06416](https://github.com/gurinderu/craft/commit/8e06416f0051fdec12deb44d8b09a3efcf1a6c9b))
* show each task its time limit and drop prompt contradictions ([f267ca5](https://github.com/gurinderu/craft/commit/f267ca5d7d9cbf69bf38e049cdc2bbfbdff9e80a))
* spell the paths in an OpenCode copy's refusal on one line ([b8ea5a8](https://github.com/gurinderu/craft/commit/b8ea5a8ccab7451bcd692a70d7a7afbdc73b09b9))
* stop before locking or indexing on cancel and cover graph caching edge cases ([a1901b9](https://github.com/gurinderu/craft/commit/a1901b9bbe762a38c523fc7144e2242616a52cb0))
* stop on balance refusals and flag inconclusive model probes ([554f5fe](https://github.com/gurinderu/craft/commit/554f5fe64a79d2fe01ab4d24b5d0a1a6434e8d9c))
* tell only lenses their rubric's gate is not theirs ([789560a](https://github.com/gurinderu/craft/commit/789560a6f8dc3e365d40b5f1974f1c7fee09bbe1))
* the delegate is wired to the stream's lost events by one constructor, and the writer counts what it lost ([180561b](https://github.com/gurinderu/craft/commit/180561b9518d8a1c2377325af41e67441c971754))
* the lens note says the gate ran or was read from CI, naming no tool ([88c2f6f](https://github.com/gurinderu/craft/commit/88c2f6f434e74c1dbc6f8a9ecd89d96cdb71fadb))
* the mutants judge a dev shell's way as resolved through links ([513ce2b](https://github.com/gurinderu/craft/commit/513ce2beefa0ecc4f96e2f365a27df6604acdf0a))
* the mutants refuse a dev shell under a path holding a single quote ([b6c7c9e](https://github.com/gurinderu/craft/commit/b6c7c9e070d07564f359e4444ca5b9f7fb55c892))
* the run-directory loop passes clippy at zero warnings ([0d809cc](https://github.com/gurinderu/craft/commit/0d809ccb00d707c706bf36d7b079ff4928cc890f))
* verify agy publication outside the stage and preserve failure status ([bfb289a](https://github.com/gurinderu/craft/commit/bfb289a14154ae176ff7b87e662633b1f3ec3de1))
* wait out both budgets, and keep no time cut another review's index or an unread first recheck made ([eab44ec](https://github.com/gurinderu/craft/commit/eab44ecf606ca41c17f54794b80b634662268ceb))
* **xtask:** read a backtick a template literal escapes as a bare one ([971ed31](https://github.com/gurinderu/craft/commit/971ed3116953a59d32017ae97327cdab11b6c21c))
* **xtask:** read a string naming a skill by its prefix or backticks without the word skill ([113b327](https://github.com/gurinderu/craft/commit/113b3272ed3d08081dffc5584d8beeea3527c9cc))
* **xtask:** read cfg(test) by its own terms and skill names in any case ([987379d](https://github.com/gurinderu/craft/commit/987379de547bdbe35cae96e632c2bf36a21faace))
* **xtask:** read skill names in the binary's strings as agent bodies are read, and in host scripts ([6ed6229](https://github.com/gurinderu/craft/commit/6ed62296bad63f0293944dd0fa206e522ee22f15))


### Performance Improvements

* **review:** tighten round reruns, ruleJudge filtering, and money signal ([fc21590](https://github.com/gurinderu/craft/commit/fc2159043280345f72e587d878d48c88f376cb5a))
* **review:** tighten round reruns, ruleJudge filtering, and money signal ([dee9449](https://github.com/gurinderu/craft/commit/dee9449083f21bf3debc836cd7a056d317449e69))

## [0.67.0](https://github.com/gurinderu/craft/compare/v0.66.0...v0.67.0) (2026-12-13)


### Features

* **cli:** retro prices a run with no cost of its own from its task ledger ([5029612](https://github.com/gurinderu/craft/commit/5029612488f0399283ebe5ebf900fa5d9b79c094))
* **retro:** price a run with no cost of its own from its task ledger ([7878f2e](https://github.com/gurinderu/craft/commit/7878f2e166933b883dec3cb9bbd44f3d6334173d))


### Bug Fixes

* **cli:** a resume files a limit stop its submit never filed, and a lost submit's stop is filed again from the state under the run's lock ([ce49bdf](https://github.com/gurinderu/craft/commit/ce49bdf67e0ee193cdf929bb4df457e4305c3982))
* **cli:** a resume says a held stop's record waiting in a conflicting intent ([0ebbfa2](https://github.com/gurinderu/craft/commit/0ebbfa2de8707eda52c5611042938ea24ee9ce83))
* **cli:** a stopped triage or audit files one INCOMPLETE record, and a busy resume keeps its saved line ([8490061](https://github.com/gurinderu/craft/commit/8490061cd9d2d00d5389963eec06bd6396e77d3a))
* **cli:** an OpenCode run takes craft's root from OpenCode's own trusted copy, never from a repository's rules ([74b1ed7](https://github.com/gurinderu/craft/commit/74b1ed7a2aa25731e5b1a926fe9dc0f7ae86f071))
* **cli:** file a stopped triage's or audit's INCOMPLETE record once, and tell a resume's line under the run's lock ([e1cb8d7](https://github.com/gurinderu/craft/commit/e1cb8d7130f3f1160b52196f77ac39a116efaf7f))
* **cli:** file a triage's or audit's limit stop from every driver's submit and say what that filing did ([aa297ec](https://github.com/gurinderu/craft/commit/aa297ec8cd4b86ae1fb00692df719c2bbe853dd1))
* **cli:** file a triage's or audit's limit stop from the native driver alone and keep a resume's line in its step's own save ([d1f7835](https://github.com/gurinderu/craft/commit/d1f78357f64cf3a30146665b22e0f8d48b71ec13))
* **cli:** the OpenCode memory recall reads no craft skill outside the repository ([87342a6](https://github.com/gurinderu/craft/commit/87342a63d356aa81ca0ac054ea278fcbcdf6d7e0))
* **opencode:** a cached copy's real place is its way from the cache, no link below the cache, checked once it is resolved ([74a8929](https://github.com/gurinderu/craft/commit/74a8929e2d05c980a98f5386925b15d8b66b3665))
* **opencode:** a private group is no other user's primary group either ([28daaef](https://github.com/gurinderu/craft/commit/28daaef1db63978aa8a705286c5899b4a5defa7f))
* **opencode:** a shell-launched run takes OpenCode's own package as its root, and no task goes to an agent that may not read the root's skills ([7813aca](https://github.com/gurinderu/craft/commit/7813acaba7168d1b80eb01376e93a3f198bd18cc))
* **opencode:** bound the package probe at the repository's top, through links, and to regular manifests read outside it first ([fad3931](https://github.com/gurinderu/craft/commit/fad3931508d784ef5b79e6cc0d14807761431c23))
* **opencode:** refuse a cached copy reached through a symbolic link under npm ([db65a5e](https://github.com/gurinderu/craft/commit/db65a5e2a44424636e4e49819785dfaa1cf4c533))
* **opencode:** take no repository-written rule as the package root, find the package through the recall's rule too, and test the root where ready() wires it ([5ea7db7](https://github.com/gurinderu/craft/commit/5ea7db71d4295d60d07581a6173bbb0b288932c5))
* **opencode:** take only a copy fetched from craft's own source that OpenCode keeps, check every file in it, accept a private group's write bit, and say why a copy is passed over ([4d56203](https://github.com/gurinderu/craft/commit/4d562036e038304e43ad5a5cb06ff42d5322fe7c))
* **opencode:** take OpenCode's cached package of this release as the root only when the user alone owns and may write it, never from an agent's rule; hold the two wildcard matchers to one case file ([25ddc5e](https://github.com/gurinderu/craft/commit/25ddc5e7225ef8361c99428ebb5611b7605b6a1b))
* **opencode:** the memory-recall agent's message names no skill file outside the repository ([9c3efb1](https://github.com/gurinderu/craft/commit/9c3efb1e5fc66f05a6441f8c54f568b828a24d1b))
* **opencode:** the recall makes step 1's calls without the memory skill, not past them ([8daf4b9](https://github.com/gurinderu/craft/commit/8daf4b9e877d6e4105fe551d80c5493be597ab6b))
* **retro:** a ledger with an unknown spend is partial, never empty ([f895eb6](https://github.com/gurinderu/craft/commit/f895eb6fe562b5829011788faa51adf181d8b208))
* **retro:** a process a task was asked for and the ledger lacks is unknown ([8a50e98](https://github.com/gurinderu/craft/commit/8a50e98ffe1093cc21d8ada8f3f14fa73988c531))
* **retro:** sum a task's asks over every settling and say only what the ledger sees ([ff5476f](https://github.com/gurinderu/craft/commit/ff5476fb21d1b608a5b0696dae09a3da0d2062ef))

## [0.66.0](https://github.com/gurinderu/craft/compare/v0.65.1...v0.66.0) (2026-12-12)


### Features

* **opencode:** recall a pinned memory store on a read-only agent of its own ([cc71cd8](https://github.com/gurinderu/craft/commit/cc71cd89a94c059af59609664299b918973a3565))
* **opencode:** recall project memory on a memory-recall agent with the store's tools, refuse a pinned MCP store no task can reach ([cfa2692](https://github.com/gurinderu/craft/commit/cfa2692324e1ce5789882c0f03bbfe3a49bc3671))
* **run:** check each model with one request before the first task ([1f7f712](https://github.com/gurinderu/craft/commit/1f7f712f94cf6aea4048217ffb34d0bde284ae6f))
* **triage:** the binary words the triage Workflow's answer ([5423842](https://github.com/gurinderu/craft/commit/5423842ebbe059875145c1b1687e1930ec3a3ff6))


### Bug Fixes

* **claude-code:** cut the engines' description and whenToUse to what a caller needs ([6da5047](https://github.com/gurinderu/craft/commit/6da504799ac0240f9ddc864ea5f3c994d4f592e7))
* **claude-code:** cut the workflow engines' description and whenToUse to what a caller needs ([3440a23](https://github.com/gurinderu/craft/commit/3440a2373e2fff1393afb297bd41e3652576c986))
* **claude-code:** name priorLedger's use and run= as absolute where the engines point ([8da772c](https://github.com/gurinderu/craft/commit/8da772c700a54d500e1b58830cc5d68cceeecc05))
* **cli:** indent a host's multi-line reason and notes under the native drivers' answers ([98562c3](https://github.com/gurinderu/craft/commit/98562c3d6a01decf9484e32c0cfc2ee34c69fd6e))
* **cli:** indent what a host said under the drivers' answers and spell delta-base's paths ([582bd44](https://github.com/gurinderu/craft/commit/582bd446f418b84c02cf9e6e17c0667cced18540))
* **cli:** spell repository bytes in task labels and in the gaps the verdict names ([8d034c8](https://github.com/gurinderu/craft/commit/8d034c8887652d81944e62ccefbc31634a684cee))
* **cli:** spell the remaining repository paths a review renders ([1184220](https://github.com/gurinderu/craft/commit/1184220ecc70afe90c42a536d74d5e1701ee9b34))
* **cli:** spell the reviewed repository's bytes wherever craft renders them ([c73104b](https://github.com/gurinderu/craft/commit/c73104b590eaf09eb548a62886150b41a0de5db0))
* **cli:** spell the reviewed repository's bytes wherever craft shows them ([bd24790](https://github.com/gurinderu/craft/commit/bd2479050eb715f4138c25132cab010565252f53))
* end a launch argument's attribution at any other craft:&lt;id&gt; span ([e4f3419](https://github.com/gurinderu/craft/commit/e4f34194c93dfaf1aa18142406e7811978c69f91))
* hold the skills' launch arguments to the keys the binary takes ([437ae48](https://github.com/gurinderu/craft/commit/437ae484e0f67eb1617093db6c1b03f48958744e))
* **memory:** memory-recall is offered no grep, and a triage saved before the pin was recorded reads it when loaded ([6522b0e](https://github.com/gurinderu/craft/commit/6522b0ea008abf75658511a07811f127edc0732a))
* **memory:** the recall prompt names the pinned backend, memory-recall serves only a pinned MCP store, and reads no .env ([8a8c020](https://github.com/gurinderu/craft/commit/8a8c02052ab0872fdbad13cd5e16717f5b5e6f30))
* **opencode:** match agent-file patterns with a wildcard matcher, not a regular expression ([f9baaa2](https://github.com/gurinderu/craft/commit/f9baaa2e3a01ac8624281990f43c979d48a22650))
* **opencode:** the memory-recall agent is offered no network-shaped or host-management tool ([db50814](https://github.com/gurinderu/craft/commit/db50814ef63fb3ee5375573c600b1e432a7c73a9))
* **opencode:** the memory-recall agent is offered only tools whose names read and none of the repository instructions ([c0d073b](https://github.com/gurinderu/craft/commit/c0d073b411ee76a99e32fd1d15f1097444a5495f))
* **opencode:** the memory-recall agent reads nothing outside the repository but craft's skills, its brief in the message ([14fe9fb](https://github.com/gurinderu/craft/commit/14fe9fbd2fa4675c66c925034a27faa6102a4100))
* read launch arguments listed as bare names after add or pass ([158cdeb](https://github.com/gurinderu/craft/commit/158cdebed3f3e06f183c91fb848efc1d9d2d3611))
* read the last name of a serial-comma launch argument list ([cc64708](https://github.com/gurinderu/craft/commit/cc64708abb5ebcec1993b8c8b7f951d0c76890a1))
* **review:** a refused resume files no stop record of its own ([d12e8d9](https://github.com/gurinderu/craft/commit/d12e8d93627aa0c6a68860098bab877e04f484dc))
* **review:** answer a resume that finished the run under a signal as finished ([5919789](https://github.com/gurinderu/craft/commit/591978929e8265ebf5e6fa7a0c28f829ec46fca6))
* **review:** carry past a lost resume save only a stop its identity finds ([6ebab33](https://github.com/gurinderu/craft/commit/6ebab33d456f89cb42a0719adbad219da489a17f))
* **review:** file a failed stop record once, whatever moves the run on ([a73e2d7](https://github.com/gurinderu/craft/commit/a73e2d7791aed757753c4df94057b986f73ccd05))
* **review:** file a stopped segment's unfiled record again on resume or a submit past it ([178d849](https://github.com/gurinderu/craft/commit/178d849d43879d9c4d26eb1b0ee85c0db65b710c))
* **review:** keep a driver's failed stop through every way a run moves on ([85492ca](https://github.com/gurinderu/craft/commit/85492caf25420bc3d09dedcc37864044fb08d556))
* **review:** keep intent in a light pass over prose, and read the prose check's scope after its instruction ([75ae8a5](https://github.com/gurinderu/craft/commit/75ae8a5751d6b50818ce26db9082767995ec7a76))
* **review:** mark the segment a resume set aside in the run's state ([21d4cc0](https://github.com/gurinderu/craft/commit/21d4cc02cfd530ceb0a1c57f46729a8bed46fb97))
* **review:** name every changed file no lens read, and send prose to the general lenses ([35739a8](https://github.com/gurinderu/craft/commit/35739a8d87aa839bdfb6539722b1883c27f3f1f5))
* **review:** set nothing aside a resume cannot mark; read a state it cannot load as standing still ([48817cc](https://github.com/gurinderu/craft/commit/48817cc238e9726f3eddd0c2d326b7790246067d))
* **review:** show the mutants wait in the OpenCode and pi progress ([01e7a27](https://github.com/gurinderu/craft/commit/01e7a27ca60765c787d87bbc639da1ddf7887f7a))
* **review:** tell a refused resume's segment by the run's state, and file what waits ([5154996](https://github.com/gurinderu/craft/commit/5154996e96743276b146564f06f683e4c777dca7))
* **review:** tell a state never moved from a read that failed, and retry an unmarked stop in place ([df04c56](https://github.com/gurinderu/craft/commit/df04c56cb048700fabec25ac3a26e10d39b3b6e2))
* **review:** wait for the change's mutants up to their own budget ([95bec79](https://github.com/gurinderu/craft/commit/95bec79acca51a042fcd103ac27e4a1d583311f1))
* **review:** wait for the change's mutants up to their own budget ([f8a34f6](https://github.com/gurinderu/craft/commit/f8a34f630aa42f43a8dcb480688ef35270599e3d))
* **review:** watch a resume's submit, end a stopped wait within its grace, fit the Claude Code submit ([aabb5d1](https://github.com/gurinderu/craft/commit/aabb5d1ef988aa89ace7a1590c1b0c21e4de51a5))
* **run:** count any body opening with markup as a proxy's page ([9faf4a6](https://github.com/gurinderu/craft/commit/9faf4a6c05fb9ceeae9d99d54bd1c9881871abd9))
* **run:** judge a probe's refusal by the marks its host carried ([3f9d578](https://github.com/gurinderu/craft/commit/3f9d57812be70a0aea2f62e18217ba6938f15c59))
* **run:** never stop a run at preflight on a proxy's page ([c483efe](https://github.com/gurinderu/craft/commit/c483efe47462a7820e7e3e2ec9f3ef0c4b3a187c))
* **run:** read a probe's refusal only from the host's own marks ([e8156e8](https://github.com/gurinderu/craft/commit/e8156e8f0e6e9420e0a31a2f51ec387a7903f655))
* **run:** read a resumed run's pending recall and launcher records from its own kind's state ([acc46e7](https://github.com/gurinderu/craft/commit/acc46e7f59587ee868e1730544354bd920bb64f9))
* **run:** refuse a resume whose recall is pending on a host that cannot reach the pinned store ([d3a8b41](https://github.com/gurinderu/craft/commit/d3a8b417a96d17f4641d1fc7f1306ac8140e2453))
* **run:** stop a run at preflight only on a clear refusal ([812ec1c](https://github.com/gurinderu/craft/commit/812ec1c59b6b4c5324d02a40a986f8b42e61d975))
* **run:** the recall fallback note says what review-task cannot read ([380d75a](https://github.com/gurinderu/craft/commit/380d75aef18ed80e163487d6c180038411c82da8))
* **skills:** name only arguments the workflows take, and check it ([7ee6184](https://github.com/gurinderu/craft/commit/7ee61845e15f4519d197ab97616cbed2085ddd49))

## [0.65.1](https://github.com/gurinderu/craft/compare/v0.65.0...v0.65.1) (2026-12-11)


### Bug Fixes

* **opencode:** ask nothing for craft's own agents and read a 2.x session's agent at its prompt ([eecf2a9](https://github.com/gurinderu/craft/commit/eecf2a9daae59e5efa06267e3fcc6df5b16a3d8a))
* **opencode:** forget a deleted session in the work hook ([5e1288c](https://github.com/gurinderu/craft/commit/5e1288cee7fc354089d3269f1867a624ab1c1880))
* **opencode:** keep the work hook silent for craft's own agents ([bc1ac7f](https://github.com/gurinderu/craft/commit/bc1ac7f9fad553fe29dd17062182e59cee2485bd))
* **opencode:** keep the work hook silent in craft's own agents' top-level sessions ([0d7cab2](https://github.com/gurinderu/craft/commit/0d7cab2f4e7fe8f668bf42e10bbe3185f107421d))
* **review:** delta-base prints the merge-base the lenses read from ([4f49be6](https://github.com/gurinderu/craft/commit/4f49be6c60b95de3a4c8d0de3b39f0d907a9f4a1))
* **review:** read the copy's cargo config when listing a mutants run's targets ([7bcc5d4](https://github.com/gurinderu/craft/commit/7bcc5d491224b6b7c88585c628eb432278991e63))
* **review:** read the workspace's targets for the mutants with the copy's own cargo config ([7c2163f](https://github.com/gurinderu/craft/commit/7c2163ff5a996f558ccd815e31caef1ed3fb502c))
* **review:** start the dev shell beside the mutants copy and read the metadata past a hook's words ([9538925](https://github.com/gurinderu/craft/commit/9538925fbf2b3c6e34ff7e1e3a9fdcf1d8af641f))

## [0.65.0](https://github.com/gurinderu/craft/compare/v0.64.0...v0.65.0) (2026-12-11)


### Features

* **review:** read a delta after a trunk merge from a synthetic base ([f00bf10](https://github.com/gurinderu/craft/commit/f00bf10a616f63dfc9274402a1d8a4b7d9dc15fb))
* **review:** read a delta after a trunk merge from a synthetic base ([09b4cc0](https://github.com/gurinderu/craft/commit/09b4cc030c7ccd48ecbc52c423b7a92df12f00c1))


### Bug Fixes

* **cli:** bound git's search where cargo-mutants starts beside the copy ([44197fa](https://github.com/gurinderu/craft/commit/44197fa382b5e77cf7b90b3e35b5b7fb45db7027))
* **cli:** count a mutants sample over the packages whose baseline passed ([726043b](https://github.com/gurinderu/craft/commit/726043b5f2ba65c1e122d1068b9332d9882afa8c))
* **cli:** count only the packages the clippy cap left out, and say what builds them ([3c3bef2](https://github.com/gurinderu/craft/commit/3c3bef2e23beb31c0f20ab25e017f8ed2c43f9b3))
* **cli:** keep every git call in the mutants copy to the copy ([bb38c61](https://github.com/gurinderu/craft/commit/bb38c616771d1750eb01c430e50e7813d9c9a4d4))
* **cli:** keep the mutants copy's git calls inside the copy ([0793e98](https://github.com/gurinderu/craft/commit/0793e98f291402f8a174626b79dd16dfcdab116a))
* **cli:** leave a failed baseline's mutants out of a mutants run's short count too ([3a547b7](https://github.com/gurinderu/craft/commit/3a547b767d29ca7ece6f667693a16c6d3efc11be))
* **cli:** say which packages the capped clippy runs were given, never that clippy ran on them ([a4c0943](https://github.com/gurinderu/craft/commit/a4c0943f3bc26bc452892166867ca1298b2a9511))
* **opencode:** heal the records directories from the top down, through a descriptor ([31d4924](https://github.com/gurinderu/craft/commit/31d492442974d550c5b864ae28eeadf90f1f7d9e))
* **opencode:** judge a 2.x session's record before opening it ([dd6f32d](https://github.com/gurinderu/craft/commit/dd6f32dd4185ca17d1fb08a73f95b12801c01a4c))
* **opencode:** judge the records directory's parent too ([506d93e](https://github.com/gurinderu/craft/commit/506d93e431d225a7d407e00eff6bae6dec0050af))
* **opencode:** judge the way to the records up to the home, and say when they stay in memory ([c00ea0f](https://github.com/gurinderu/craft/commit/c00ea0fdeadf4039592ece43b0e012bd1f650598))
* **opencode:** keep a 2.x session's record while the hook log holds its line ([f0944e9](https://github.com/gurinderu/craft/commit/f0944e989d8674e325448d4042a5b1a1ad9fb094))
* **opencode:** keep memory's lines when a healed record fills the bounds ([76177eb](https://github.com/gurinderu/craft/commit/76177eb62e95f918082d022e81d11e5dd9b78dbe))
* **opencode:** keep the 2.x work hook out of the human's message ([2a928df](https://github.com/gurinderu/craft/commit/2a928df64200ebdf3967c8629fcff8cb15ef95d4))
* **opencode:** keep the 2.x work hook whole when one of its hooks fails ([a9a1eeb](https://github.com/gurinderu/craft/commit/a9a1eeba64bcb213dc924991d273094c9191cdf9))
* **opencode:** keep the work hook's lines out of the human's message on 2.x ([baa1f27](https://github.com/gurinderu/craft/commit/baa1f2749d1b283ba02db2135d5dfd0d7549d69c))
* **opencode:** keep what a 2.x session was told across a restart ([5dd6de0](https://github.com/gurinderu/craft/commit/5dd6de03e2bac7fc31d7e48974dc9dfc046007ac))
* **opencode:** make an older craft's group-writable ~/.craft private, and tell the model when records stay in memory ([d667e22](https://github.com/gurinderu/craft/commit/d667e22405f54f01ab92de7b6dec7b665606333e))
* **opencode:** never lose a 2.x session's record on disk ([4f7af51](https://github.com/gurinderu/craft/commit/4f7af51b3412332b5ccb910ffd7b668cf5b5f2d9))
* **opencode:** read a 2.x session's record safely and heal it ([c2caf1e](https://github.com/gurinderu/craft/commit/c2caf1eddbf35031d07d99593ffe31871b324ed2))
* **opencode:** release every 2.x hook when one release fails ([34908e1](https://github.com/gurinderu/craft/commit/34908e1bb49dc011df5d1032e367d737e1f6a7a8))
* **review:** close a synthetic delta base's lens label with the template's one period ([9f6550e](https://github.com/gurinderu/craft/commit/9f6550e1d086e6fc8c4d57ae1ec4560dd00ada3e))
* **review:** date a re-kept delta base anew, and let a keep ref go only as read ([782dbed](https://github.com/gurinderu/craft/commit/782dbedf55e51dfb0100a24c2b7c79670de3fcdd))
* **review:** end a delta holding only a clean trunk merge as nothing to review ([47c9e6e](https://github.com/gurinderu/craft/commit/47c9e6ea34ad54073db732812f37227e37d4a16e))
* **review:** fall back to the whole delta when the change cannot be read from its synthetic base ([38067d4](https://github.com/gurinderu/craft/commit/38067d43c3a5194c981c4f8dbcddf69b5b140e25))
* **review:** keep a comment's lines on the base given, and document delta-base ([ef76ad2](https://github.com/gurinderu/craft/commit/ef76ad2a586614f97a381d92f5b48908e84b6283))
* **review:** keep a run's synthetic base dated by every step, and read a keep ref's age as it is let go ([89a645d](https://github.com/gurinderu/craft/commit/89a645d3f25dc265a63502ce147971e60758ec04))
* **review:** keep publish's unread tests out of the library build, and clippy's lints ([5edb459](https://github.com/gurinderu/craft/commit/5edb459bca362083bf64078b633ce339e36e2358))
* **review:** make a resumed run's synthetic base again before the step reads it ([9a8bc52](https://github.com/gurinderu/craft/commit/9a8bc52ad0093198a3bfd4dee3a10ba98a1da61d))
* **review:** make a stopped run's synthetic base again on its resume, and say a base it cannot keep ([ac716eb](https://github.com/gurinderu/craft/commit/ac716eb41e97066cba3f74f526ec892436debea1))
* **review:** publish a --delta round's findings on its synthetic base's lines ([4ce890e](https://github.com/gurinderu/craft/commit/4ce890ef6e16d48785981dab963d6df75ef4c282))
* **review:** quote the command showing a seam's merged change for a shell ([a2cd0c2](https://github.com/gurinderu/craft/commit/a2cd0c222ea8819a573f95bbebd0ac417a51df6b))
* **review:** take a merged parent out of a delta only when it is the trunk's ([d831c0d](https://github.com/gurinderu/craft/commit/d831c0debb7b47bbb1bebbb9abe907133f3ff92a))
* **review:** the audit's prose rubric names only what the installation holds ([5cd6c97](https://github.com/gurinderu/craft/commit/5cd6c97424ec049c010a83237575d1e25ef9d46c))
* **review:** the safety and concurrency lenses load their topic skill, and six Rust rubric rules are corrected ([bba7362](https://github.com/gurinderu/craft/commit/bba736239f5395f5494130958eb794566065b7bf))
* **skills:** hold CON-005's lost-Send clause to the harm cap ([1dda4c0](https://github.com/gurinderu/craft/commit/1dda4c0a7e833f4d18581e03072698e1e72ed3d9))
* **skills:** hold Send and Sync each to its own condition in CON-005 ([4786971](https://github.com/gurinderu/craft/commit/4786971e80b0f577aca46ef815944fa0b3bb5527))
* **skills:** name the bound on T that makes a CON-005 impl sound ([40cb506](https://github.com/gurinderu/craft/commit/40cb5063f7e317c8432874d55468df4f03b0543e))

## [0.64.0](https://github.com/gurinderu/craft/compare/v0.63.0...v0.64.0) (2026-12-09)


### Features

* a task the OpenCode plugin delegates carries its child session's spend ([4d6d8d6](https://github.com/gurinderu/craft/commit/4d6d8d6a066ad8dac0650322b5253d14fcc4ad86))
* **cli:** a review under an allowed list names the repository reviewers added since it was written ([c77595a](https://github.com/gurinderu/craft/commit/c77595a06f9393a8caf1072550bb01fcd997862c))
* **cli:** craft init writes the composition a repository runs today as its allowed list ([934fbf9](https://github.com/gurinderu/craft/commit/934fbf9f90d1a04e079d475ae4b4297a143d168f))
* **cli:** craft init writes the lens composition a repository runs today as its allowed list ([4475ab5](https://github.com/gurinderu/craft/commit/4475ab51e3bee3647c9db1a2750099e10584ffb6))
* **cli:** craft runs tasks reads each run's task ledger ([da96ce6](https://github.com/gurinderu/craft/commit/da96ce6fc522870acc8f3779ee2fbb0531970ae6))
* **cli:** keep each task's spend, size and outcome in the run's task ledger ([9999746](https://github.com/gurinderu/craft/commit/9999746f02a7fb9521072466a1e95d836dbeabb6))
* **cli:** keep each task's spend, size and outcome in the run's task ledger ([909368f](https://github.com/gurinderu/craft/commit/909368f7369470423874c676c000a921829180f5))
* **cli:** name the repository reviewers added since an allowed list was written ([9c85fe7](https://github.com/gurinderu/craft/commit/9c85fe7160cf71770dce6cc6b22bf084c0175d39))
* **cli:** read macOS ACLs so the review's mutants run there ([cc17046](https://github.com/gurinderu/craft/commit/cc170467c325161a08ced707d84c5b2653d5492b))
* **cli:** read macOS extended ACLs on the way to the review's mutants copies ([ce3f42b](https://github.com/gurinderu/craft/commit/ce3f42b4d17a349780a6f31c1bda9188fd58a137))
* **cli:** run the review's mutants against each package's unit tests and sample what the budget cannot hold ([0c0ecdb](https://github.com/gurinderu/craft/commit/0c0ecdb717bea88adca5b7a63322e98960715241))
* **review:** mutants run their package's unit tests and a sample that fits the budget ([1529e3e](https://github.com/gurinderu/craft/commit/1529e3e218ac183f8b1242d588766a64abc7604c))
* **xtask:** check-skill-examples, the skills' rust blocks compile ([1fe1cb6](https://github.com/gurinderu/craft/commit/1fe1cb623e9b9a20aa3e90c9b91eabae5a83e8b5))
* **xtask:** compile-check the Rust examples in the skills ([be98376](https://github.com/gurinderu/craft/commit/be98376f5ae641d3aa9752df2c8997f26226b820))
* **xtask:** count fragments in check-skill-examples without telling each ([865e9f2](https://github.com/gurinderu/craft/commit/865e9f20ad5ddf59e379368ac6d0ebc2e139ea9f))


### Bug Fixes

* a delegated task's spend is its child session's totals, and a spend no number holds leaves the reply standing ([aeaeddc](https://github.com/gurinderu/craft/commit/aeaeddc6ee92c1fb8091998def66c57cb0524c9c))
* a delegated task's spend parts are read apart, and a session read never holds its reply past the task's deadline ([b0ffbec](https://github.com/gurinderu/craft/commit/b0ffbec127815c2f9fdf06a48d07bc3fc96f7735))
* a denied or rate-refused process keeps the spend its host said, each refused one an attempt of its own ([fffbecb](https://github.com/gurinderu/craft/commit/fffbecb6d066e450fa07973b648da4021dfa6308))
* a failed run keeps the spend its host said, and the given-up run's spend lands on its own task ([0791155](https://github.com/gurinderu/craft/commit/0791155838149bf0e19e2733006e67b34149f28a))
* a session read after a task was given up is not waited for ([c3bb067](https://github.com/gurinderu/craft/commit/c3bb0674e5f1f8f21b93d1f0ec232b1463cb859f))
* a session read not raced after an abort fails quietly ([809f2b1](https://github.com/gurinderu/craft/commit/809f2b1b723de78a7715022074c3117980c5ce69))
* a task that gave no answer keeps the spend its host said on its attempt ([f83b676](https://github.com/gurinderu/craft/commit/f83b676ed98fdb76f926e0245b7d00a8c50acd36))
* a task the pace asked again for the request rate shows as retried, not failed ([e20698f](https://github.com/gurinderu/craft/commit/e20698f41ae794f4b88aa3ad10ec15836c847414))
* **cli:** [allowed_from] stands only for the list it was written with ([ebc7be4](https://github.com/gurinderu/craft/commit/ebc7be4b0e309d9f51d32f3d09077698e6e33e14))
* **cli:** a count a host says that is no whole number of tokens leaves the spend unknown ([51dba35](https://github.com/gurinderu/craft/commit/51dba3525e075edd071f5f9aea362ca3cf992c15))
* **cli:** a lost step after the pace gave up on the request rate is filed for the rate, not the usage limit ([e766c61](https://github.com/gurinderu/craft/commit/e766c6140f25092d9e92736db264612478971abd))
* **cli:** a pi message with a bad count keeps its price ([27a5863](https://github.com/gurinderu/craft/commit/27a5863bd1009a194a0c4728e91bcdada615bfc5))
* **cli:** a run the pace gave up on for the request rate stops on its own cause, not the usage limit ([3e3228d](https://github.com/gurinderu/craft/commit/3e3228d834dec4f6ee7efa4d89c7f555a2bf7ab5))
* **cli:** a task's spend summed past what a count holds is unknown, never a panic or a wrap ([dbb9988](https://github.com/gurinderu/craft/commit/dbb99886d77cd481f0584f406391052185913f87))
* **cli:** count a lens finding a rule flood's roll-up folded by the one folding it ([0957d2a](https://github.com/gurinderu/craft/commit/0957d2a7ba8874283327933f67ec42f401e3e257))
* **cli:** file a lost step after a rate give-up for the rate, not the usage limit ([96babb1](https://github.com/gurinderu/craft/commit/96babb1b7d5c1eee63742be1d0d29029e006e918))
* **cli:** keep unknown spend unknown and every lens finding counted by the one it settled as ([cf8e168](https://github.com/gurinderu/craft/commit/cf8e16844454caf70f8b65c6f8dd8361948258a6))
* **cli:** lint each workspace's changed packages in one run, run semgrep beside them, and name a tool the gate budget never started ([eff25c9](https://github.com/gurinderu/craft/commit/eff25c939695b42b8f5493540843fb6f6d9aa158))
* **cli:** name only Codex's own error lines and keep a host's error out of the retry's prompt ([758cdd9](https://github.com/gurinderu/craft/commit/758cdd9c8771286f027dee94af4a612159fb3b78))
* **cli:** run the review's mutants on a copy outside the reviewed workspace ([be1483f](https://github.com/gurinderu/craft/commit/be1483f11b577f5e2517fc9876ca6efd8f0b63a7))
* **cli:** stop on a provider's balance refusal and name a host's error in its task's failure ([fc2c4e4](https://github.com/gurinderu/craft/commit/fc2c4e4beb5dc54035fb45d542df2a080425ce60))
* keep the pr-reply hook's marker private, trust a group private only under account sources that list every account ([66899d0](https://github.com/gurinderu/craft/commit/66899d07036178d03259beeeaa1a7cbe55aac678))
* make ~/.craft private to its user wherever craft is the first to make it ([2f58583](https://github.com/gurinderu/craft/commit/2f58583179054e9180e576a15bbb20123d48cf04))
* **opencode:** delete each task's session once its answer is read ([a449d88](https://github.com/gurinderu/craft/commit/a449d88fcde41744c25ed7197e615cbf0c7624bb))
* **opencode:** delete each task's session once its answer is read ([c5a81e7](https://github.com/gurinderu/craft/commit/c5a81e75ac10e68586d64792e4a43b2fed0bc037))
* **opencode:** say plainly that a timed-out run keeps its session ([18e0621](https://github.com/gurinderu/craft/commit/18e0621c817c644e1d08e3434f281e20d7231fe9))
* **review:** a copy's directories are opened by descriptor, no link followed ([05a4333](https://github.com/gurinderu/craft/commit/05a433392b41dd7c4ff825f6790f902d254cf5c0))
* **review:** a copy's directories are opened by their own descriptor, a mode by name only where one cannot be opened ([4649237](https://github.com/gurinderu/craft/commit/464923782b09f92c663968dd6aea3cbdaeb06b0d))
* **review:** a copy's walk takes the platform's mode type; the parent-swap test covers both ways in ([680059b](https://github.com/gurinderu/craft/commit/680059b57ca29517eb176c162afe7e543bcac873))
* **review:** a mutants copy holding a read-only directory is removed ([84b72f6](https://github.com/gurinderu/craft/commit/84b72f6727d1af93bd2c3fd8a4ec9ec84ee74434))
* **review:** build the mutants in the copy's own target directory, and carry a toolchain file above the checkout ([6f453b6](https://github.com/gurinderu/craft/commit/6f453b66abe91257a140737d59442bb81c74400c))
* **review:** carry the checkout's toolchain file beside the copy, and probe cargo-mutants outside the checkout too ([b25f93b](https://github.com/gurinderu/craft/commit/b25f93bfd5fec24bceb0de5ee72f194aff945bf8))
* **review:** check the way to the probe's directory before cargo-mutants is asked there ([d2cd92b](https://github.com/gurinderu/craft/commit/d2cd92bb49ba67d5bb0306d1e1b96a3bf159d57d))
* **review:** judge no directory safe where craft reads no ACL ([81b553f](https://github.com/gurinderu/craft/commit/81b553f85b9073229d3986d62bb43b3531e24539))
* **review:** let a sticky directory pass only when it is open to all ([c626957](https://github.com/gurinderu/craft/commit/c626957c21182caa62170bb7577e04470559a81f))
* **review:** let the user's private group write the way to the mutants' copies ([f3b5288](https://github.com/gurinderu/craft/commit/f3b5288a614749ad08688f8e69bed50b74841d37))
* **review:** lint a workspace whose virtual root alone changed as a whole, and start no tool the gate budget leaves under a second ([215df8a](https://github.com/gurinderu/craft/commit/215df8ae65aa250c6a40926979f11a264ed0945d))
* **review:** name each red diagnostic of a run over several packages by the package cargo reported it in ([e5e5ab4](https://github.com/gurinderu/craft/commit/e5e5ab42321721e520b422a17c1457821a03c34b))
* **review:** name the copies left under a way that is refused ([297b901](https://github.com/gurinderu/craft/commit/297b90186b60b1579113bd8ce15a990b93f0d9ca))
* **review:** no mutants run after one that did not finish; tests across packages and the hand-set timeout ([824a650](https://github.com/gurinderu/craft/commit/824a65008b43167a305f1246d874961a63d53e01))
* **review:** one clippy run per workspace, semgrep beside the clippy runs, and a tool the gate budget never started named so ([be54a7b](https://github.com/gurinderu/craft/commit/be54a7b9ccbdfdab9bba9a4160935df9d9335f18))
* **review:** probe cargo-mutants under the checkout's toolchain file, as the run ([9f42456](https://github.com/gurinderu/craft/commit/9f42456280d3be6278f247ce80df4810fdef7b77))
* **review:** refuse a directory carrying an NFSv4 ACL, and name a file system without POSIX ACLs as the cause ([605e835](https://github.com/gurinderu/craft/commit/605e83522b36d5e974b942259b97233da28e4c0f))
* **review:** refuse a private group's pass where a POSIX ACL lets another account write ([55a8d18](https://github.com/gurinderu/craft/commit/55a8d18d4055f2ce26a463c86e50fa97e7e1c497))
* **review:** refuse a private group's pass where the file system keeps no POSIX ACL ([85fdd49](https://github.com/gurinderu/craft/commit/85fdd49997f888dcc6c8925eaf5564c0f6c4e89d))
* **review:** refuse a sticky directory open to all on the mutants' way, naming the planted cargo config and the way out ([f073a7d](https://github.com/gurinderu/craft/commit/f073a7d378821d8d1d8d6a036faea63345dd47e2))
* **review:** start cargo-mutants beside the copy, its paths whole and no hook's repository handed on ([1ec8789](https://github.com/gurinderu/craft/commit/1ec8789274b4cf17c3d5ec5594ea8d38d43578a3))
* **store:** know the home's ~/.craft under any spelling of its path ([d88fdee](https://github.com/gurinderu/craft/commit/d88fdee433b782bb1074736e902de95addd2cca9))
* **store:** make ~/.craft private when a path makes it on its way out by .. ([a30fd8d](https://github.com/gurinderu/craft/commit/a30fd8d1350e54e157639924a7b2454cb5ef9019))
* **store:** make only the home's ~/.craft private, not a .craft elsewhere ([2479dde](https://github.com/gurinderu/craft/commit/2479dde91179d28d75f38ef782c3ec1be5aa0a9d))
* **store:** read a .. out of a directory not made yet as the home's ~/.craft ([a864721](https://github.com/gurinderu/craft/commit/a86472194a752069f9b7c27ba68c67115cc4c88d))
* **store:** read a relative path from the working directory when making ~/.craft private ([ab125d0](https://github.com/gurinderu/craft/commit/ab125d0e862b711ec038451bea73e04808a243a7))
* the Claude Code drivers say a stop on the request rate in its own words ([7aea8d9](https://github.com/gurinderu/craft/commit/7aea8d934637d5199c6103a397f6ae94dbd5e2ea))
* **xtask:** class a name missing from a linked crate as SUSPECT, and keep a ? in the block's own closure the example's ([2ad6b0d](https://github.com/gurinderu/craft/commit/2ad6b0d8a9525d7d2d1e7421f54a8c7dd347539b))
* **xtask:** class a parse error on the wrapper's lines and a lint at error level as SUSPECT ([2792fcc](https://github.com/gurinderu/craft/commit/2792fcc9e98c7c97f41923c0a6d383a5ce24814b))
* **xtask:** clear a stale directory from the scratch crate, name the file an I/O error is about, and spare the baseline on any unreached block ([2c1212a](https://github.com/gurinderu/craft/commit/2c1212a961a6d84dab2939b801958d74f6025c9e))
* **xtask:** end the walk back through macro expansions when a span has none ([8d527de](https://github.com/gurinderu/craft/commit/8d527de8bd562b8b1386afc07e54ad0c0031af9a))
* **xtask:** excuse a ? conversion only where anyhow's blanket From refused it, not a closure's own error type ([1f83173](https://github.com/gurinderu/craft/commit/1f83173cd53de4c61929a1affe71160170b53723))
* **xtask:** excuse a missing trait item only at an impl whose body is elided, and read the ? conversion message as rustc words it ([48e8062](https://github.com/gurinderu/craft/commit/48e806268979445f3f6ca23de3fefb2f8c6b8c6f))
* **xtask:** excuse only the wrapper's own ? errors as extraction artifacts ([a4c9986](https://github.com/gurinderu/craft/commit/a4c9986b9a79cf92cc6193ce85864a8d5348f7bc))
* **xtask:** excuse the wrapper's ? only when the block's items were hoisted out of it ([717831c](https://github.com/gurinderu/craft/commit/717831c3414e13444f0d1d52698f75121a5528be))
* **xtask:** read a ? by its column against the block's own closures, every path an unresolved-imports message lists, and a crashed compiler as cutting the run short ([3f866ea](https://github.com/gurinderu/craft/commit/3f866eac38334866ea54d8f12d7b61e67613c4a2))
* **xtask:** read the closures and async blocks among a macro's arguments as the block's own bodies, so a broken ? there is not excused as the wrapper's ([b8da723](https://github.com/gurinderu/craft/commit/b8da723526e705c393dc7e733f13522135896a63))
* **xtask:** refuse to lay the skill examples at a relative directory ([e25c27e](https://github.com/gurinderu/craft/commit/e25c27e023b22115ac1eea07e0196e2b7f6b2427))
* **xtask:** tell why check-skill-examples could not run, and keep a cut-short run from calling the baseline stale ([5c10f99](https://github.com/gurinderu/craft/commit/5c10f99dfd6a9537e11045e9033d970310526950))

## [0.63.0](https://github.com/gurinderu/craft/compare/v0.62.0...v0.63.0) (2026-12-06)


### ⚠ BREAKING CHANGES

* remove the craft:develop skill and its develop-cycle writer

### Features

* an allowed list of lenses in the reviewer's profile is the review's whole composition ([cf5ae28](https://github.com/gurinderu/craft/commit/cf5ae28cf10802c35c48119c2fe2564d6440274d))
* **cli:** a lost step's recovery marks the run stopped and files its stop once ([d5f5694](https://github.com/gurinderu/craft/commit/d5f56941297589a2ade5d550ab1af1dca1b9074f))
* **cli:** a review's record filed under an identity keeps it and is said found by it ([c97857c](https://github.com/gurinderu/craft/commit/c97857c85a164407609794b90ea5339cf3d7c20e))
* **cli:** the binary's drivers pace a model the provider refuses for its request rate ([d453c15](https://github.com/gurinderu/craft/commit/d453c1530096e269e7fd8e74a4a1ac2e57107c65))
* **codex:** triage and audit of a whole project through the binary, with the session's recall passed on an MCP store ([88d76eb](https://github.com/gurinderu/craft/commit/88d76eb6c709ece5882837a539420f0fdf4f094e))
* **codex:** triage and the project audit run through the binary on Codex ([123d206](https://github.com/gurinderu/craft/commit/123d2067dfd09563f2f8a829e576f17da29a2761))
* **engines:** the binary reads and judges the Claude Code engines' arguments ([e91366f](https://github.com/gurinderu/craft/commit/e91366f0c2be1f9a00bb7c4b99076d0db0aedef0))
* **hook:** offer a retro once a release's review has finished ([a799104](https://github.com/gurinderu/craft/commit/a799104c04eaf4c5c7c3630d85ed76434926ac15))
* **hook:** offer a retro once a release's review has finished ([8cc8a57](https://github.com/gurinderu/craft/commit/8cc8a5700491df665b95ae91b83aacf83f7e223b))
* one craft entry skill that every hook names ([5636494](https://github.com/gurinderu/craft/commit/56364948fa6b9aa8f972b71773e6adbece3825ac))
* **pi:** craft_triage and craft_audit tools beside craft_review ([af9fb24](https://github.com/gurinderu/craft/commit/af9fb24646a6252b9effac1cf2a9c3ffaa42be67))
* **pi:** craft_triage and craft_audit tools beside craft_review ([cd44e65](https://github.com/gurinderu/craft/commit/cd44e65ac4e5133336771d050149fe131d094b59))
* **pi:** name a stopped run's resume as the tool called with run alone ([158a608](https://github.com/gurinderu/craft/commit/158a6085d57a6fd417eb850d31780ca9a042953f))
* remove the craft:develop skill and its develop-cycle writer ([4155a9e](https://github.com/gurinderu/craft/commit/4155a9ed61ecdd4641de6e032b03fc87ebc4aaef))
* **review:** a language lens refines the general lens of its id instead of replacing it ([616f357](https://github.com/gurinderu/craft/commit/616f357ca971fa76f55d2973a50fe8a8b510f294))
* **review:** each lens gets the memory records over its files and may set a finding aside on them ([c06316b](https://github.com/gurinderu/craft/commit/c06316b949a96fdb5b5e08b97c435d2bfbf2e20a))
* **review:** hand each lens the memory records of its slice as claims to check ([203fb33](https://github.com/gurinderu/craft/commit/203fb338919a5932b870edc0d151f76836677808))
* **review:** judge the lenses' set-asides before verification ([922ade8](https://github.com/gurinderu/craft/commit/922ade8cdc5de976991acf0eee2d9770bd7db227))
* **review:** name the pull request and a release-please release mark in the step ([33b7800](https://github.com/gurinderu/craft/commit/33b7800fe2b3ea8650a5da0c6bbbb19629166e31))
* **review:** one check per lens and part of the change, whatever profiles plan it ([b329be2](https://github.com/gurinderu/craft/commit/b329be2662d17dd15288016d297d9101198ca07e))
* **review:** one check per lens and part of the change, whatever profiles plan it ([07043af](https://github.com/gurinderu/craft/commit/07043afb1912ad8ca65f3de2c8fbee0d6b283264))
* **review:** plan the tests lens on a change with tests and no production code ([c9aa981](https://github.com/gurinderu/craft/commit/c9aa9819e7a1451e3402c7c681d2c04637a06c31))
* **review:** plan the tests lens on a change with tests and no production code ([3498ed9](https://github.com/gurinderu/craft/commit/3498ed9c853ae114970a14d51a1f9d31b8571e51))
* **review:** read what git shows of a memory record's intent ([d91e526](https://github.com/gurinderu/craft/commit/d91e52608adb47e7f20461eb56e8536b9198a2fb))
* **review:** refine lens lists by profile and trim the light pass to what the change calls for ([35af03d](https://github.com/gurinderu/craft/commit/35af03d56c8632e3b21c56ce1c5c48c24c04d7b4))
* **review:** stop listing release tags once a lookup timed out ([2366939](https://github.com/gurinderu/craft/commit/2366939d3f3dca327d92248057af13bd0a147304))
* **run:** pace a run's tasks per model against a provider's request-rate refusals ([d855b1c](https://github.com/gurinderu/craft/commit/d855b1cfa6d63cc3d9175f8fca2066222beb9e18))
* set findings memory answers aside before verification ([b6abb1f](https://github.com/gurinderu/craft/commit/b6abb1f5aebc0e64575938224d52f5c9b0a52c45))
* **store:** file a review's pull request and release mark on its record and index line ([1884d88](https://github.com/gurinderu/craft/commit/1884d88968c8e5cb196121e673fe0dee849c60fb))
* the binary judges a Workflow engine's arguments (--engine-args) ([73b02df](https://github.com/gurinderu/craft/commit/73b02dfe12ba135b508466c7aefc1b52a8ace3f1))
* the binary plans each Claude Code task and derives what its driver saw ([bafbae3](https://github.com/gurinderu/craft/commit/bafbae3a7dc03106b4f8fbe170a769a29033346e))
* **triage:** craft triage run takes --no-recall and --recall-degraded, as the audit does ([6289554](https://github.com/gurinderu/craft/commit/6289554de07dad563ee5062a8df31ec6ba1d3dda))
* **triage:** pass the session's recall to craft triage run from OpenCode and pi ([4dd77dc](https://github.com/gurinderu/craft/commit/4dd77dcea5444ce4b49fa3c35d1712e94d9cfc90))
* **triage:** take the launcher's recall with --no-recall and --recall-degraded ([5dff133](https://github.com/gurinderu/craft/commit/5dff133c5d47030c28598b6488b254358d778da9))


### Bug Fixes

* --all-lenses hands out a reviewer the run named as it asked, checking only those the allowed list alone names ([1ca517d](https://github.com/gurinderu/craft/commit/1ca517d649b1ec64d7df7b67033cacaee2743b65))
* --all-lenses runs the reviewers the allowed list names beside those the run asked for, never narrowing them ([32ecbf2](https://github.com/gurinderu/craft/commit/32ecbf2b65fe47f6e2bc8b2517d80d6f04d76fed))
* a --comment publication leaves the run's command, root and notes as they were ([3dcf3d1](https://github.com/gurinderu/craft/commit/3dcf3d1b3ae3d950e5ced455b8bcecff508bd35c))
* a bidirectional control is dropped from what an agent wrote ([669e384](https://github.com/gurinderu/craft/commit/669e384e053a8b5b4d283d42c1d89f1dee7be9cd))
* a carriage return ends a line in the reason a failed exit logs ([9d6b5bf](https://github.com/gurinderu/craft/commit/9d6b5bf47a6097084a6bad0c4d08816dccbe0d95))
* a command parted from its engine arguments — another mode or run — is a garbled hand-off, not the caller's argument ([4d87f21](https://github.com/gurinderu/craft/commit/4d87f216b43d989f9508e91d1f44d6357b042db8))
* a finding a lens wrote reaches the answer and the report plain ([a9dd03e](https://github.com/gurinderu/craft/commit/a9dd03e4718f773d4cb412916c118d01e47e73df))
* a held run whose stop record did not land is not told a resume files it ([1f8a1de](https://github.com/gurinderu/craft/commit/1f8a1dec82edb671130a75e8491c3b00eea20b5f))
* a held run whose stop record did not land is told a resume files it again ([0b709da](https://github.com/gurinderu/craft/commit/0b709da29bfe68db740788a8125b13dc2ac017e1))
* a listed reviewer two agent files name runs only when neither can edit ([1c9355e](https://github.com/gurinderu/craft/commit/1c9355e6c0b1d39c5f899e427f9b6377913d1a25))
* a missing login, a failed task on the stream and a redrawn progress line reach the summary as a terminal leaves them ([1e94708](https://github.com/gurinderu/craft/commit/1e947081cd56d8c21f54196ec0200f723676fe0a))
* a refusal is only what the binary prints as one; any other exit 2 — a garbled command line, a binary too old for --engine-args — is a lost step ([5700980](https://github.com/gurinderu/craft/commit/57009803deb5e21bca7c73f244136c131bb4fce9))
* a refusal's reason reaches the driver and the terminal plain, as every sink of main's ([7f64053](https://github.com/gurinderu/craft/commit/7f640534b3634c54e365433308c4c9db26a60434))
* a refused read of another run-folder file leaves the task to be asked again ([c0f8567](https://github.com/gurinderu/craft/commit/c0f8567818a1a35004a4af2d5d210b7f8458d560))
* a relative --host-bin is resumed by the path the run's tasks start it at ([00f0497](https://github.com/gurinderu/craft/commit/00f0497d090ba9746d3c52f50fc1451a94fe2350))
* a resumed review renders its prompts under the plugin root its tasks run in ([3000432](https://github.com/gurinderu/craft/commit/3000432cffefe6a9b293e8df9c17715c198df14e))
* a review saves the host binary its tasks run, resolved where they start ([6396c59](https://github.com/gurinderu/craft/commit/6396c59b575ebabdbf29fa8678007883f7d4a41f))
* a review start roots its host binary where its tasks start before its state is first saved ([4aa2e9f](https://github.com/gurinderu/craft/commit/4aa2e9f21d7ba6fc08a01d3f180660ef36d494c3))
* a reviewer the allowed list names runs on its agent file, one the run named that dies leaves the review incomplete, and one never handed out is said in the report ([bc82578](https://github.com/gurinderu/craft/commit/bc82578d7190c1de4c92eea8e8c61df2d14fa476))
* a run saved before the reviewers it named were kept apart reads a listed one the run named that dies as needed, never a gap ([4991a5f](https://github.com/gurinderu/craft/commit/4991a5fd409d79cb97c32a90e1552d200e252e90))
* a run-store table shows a cell an agent wrote plain ([5ffd30c](https://github.com/gurinderu/craft/commit/5ffd30c5faa86c6c48c0084f17602245356f50a0))
* a triage list holding an unpaired surrogate is refused by name, never read with it replaced ([56cfb8a](https://github.com/gurinderu/craft/commit/56cfb8af7eb2b4811d5bf68fcd588514cfef32fe))
* a usage limit, a could-not-look reason and a failure craft reads as its own reach the summary plain ([4334d0d](https://github.com/gurinderu/craft/commit/4334d0d62a0ff47b253054a241a0e567b0b03030))
* **agent:** a refusal past a request's free asks still holds its lane and counts toward the give-up ([5d191c7](https://github.com/gurinderu/craft/commit/5d191c7a4ee831fa9dfab407dfb753f81fa4773a))
* **agent:** ask a refused request again for free three times at most, then fail it as any other ([599c606](https://github.com/gurinderu/craft/commit/599c6063f5528c6c3aa9a6ccda10352dfaa40987))
* **agent:** carry the wait an opencode error event asks for into its words, and read its 429 by number ([7a97312](https://github.com/gurinderu/craft/commit/7a9731261288b081beb4dd783f966a05a4ba8c98))
* **agent:** count and report the hold in force; a stale refusal holds the lane's current level ([bed6010](https://github.com/gurinderu/craft/commit/bed601005a9479531421d2df7289a12a92df7c41))
* **agent:** count only an answer as accepted, so a failure neither widens a lane nor ends its refusals ([711bb2f](https://github.com/gurinderu/craft/commit/711bb2f76b5eb8e4857b4d9510b79876107a2afc))
* **agent:** count only the waits slept toward the give-up budget ([c319edd](https://github.com/gurinderu/craft/commit/c319eddc33d60fe341b3a5c7d49c14f4e8e8c814))
* **agent:** every refusal holds its lane, the longer hold kept; pin counts per model in the rule's table ([5ed1f69](https://github.com/gurinderu/craft/commit/5ed1f69e076a9d7992c33297f6b9493873990519))
* **agent:** keep what pi printed with no event as its error, and the pace's clock to tests ([5371c4a](https://github.com/gurinderu/craft/commit/5371c4ac7af69c53bae47f1554e6a9409f8642b3))
* **agent:** mark an opencode event's own 429 whatever its words say, read by the one mark it writes ([7082890](https://github.com/gurinderu/craft/commit/70828909be37aad8c2b219ad29a4a7158ed4d2aa))
* **agent:** mark pi's failed final message as its error event, apart from the agent's text ([1670d32](https://github.com/gurinderu/craft/commit/1670d32b13a9533c819685bd2b565e5f4d91eb99))
* **agent:** one rule for refusals — free asks and give-up counts per batch, only refusals within free asks counted ([49ffa2e](https://github.com/gurinderu/craft/commit/49ffa2e6633e07e3d1ad64b8112736e283d96ae1))
* **agent:** read an opencode 429 apart from other numbers, a fractional retryAfterMs, and the event's wait before its headers ([e154dc4](https://github.com/gurinderu/craft/commit/e154dc4822044c7b47308456d6dec84a56010843))
* **agent:** read the clock once per pass, so a hold ending between the starts and the wake still wakes the batch ([590e6d1](https://github.com/gurinderu/craft/commit/590e6d12bfb1b56524973610737adf0314a2fea8))
* **agent:** say an opencode error event's 429 status when its words do not ([66a1fe7](https://github.com/gurinderu/craft/commit/66a1fe753fb724f2326b85b1cd942273774fc9e2))
* **agent:** use a free ask only on a refusal at the lane's own rate, and count none past them toward the give-up ([565580b](https://github.com/gurinderu/craft/commit/565580be09b35906f84cc6761a3c8bb2c8c766c0))
* **agent:** wait the longer of a provider's hint and the backoff, and pin the pace's clock, resets, give-up and width in tests ([893a15d](https://github.com/gurinderu/craft/commit/893a15d7ca8ef6af1a56838c8c5adf82d562a2b6))
* an audit finding is a report entry rendered plain ([d73adae](https://github.com/gurinderu/craft/commit/d73adae8ff3b0404ef0abe8eec96f8b9f9ae9ccc))
* an error spelt over several lines keeps its breaks, each line after the first indented, so none passes for a line of its own ([2f88304](https://github.com/gurinderu/craft/commit/2f88304e06c419b178591ce4e2806096305d2887))
* an error the binary raises is one stderr line, what it quotes shown escaped rather than dropped ([91d7c20](https://github.com/gurinderu/craft/commit/91d7c20f40e2961f3ba34bd7c73f7fe1d1e73397))
* an escaped line leaves the backslash as written, so a refused value shows JSON-quoted once ([4fe52b8](https://github.com/gurinderu/craft/commit/4fe52b8ec9f96691a6f9a0a5f02e03c28c3b0a44))
* an escaped line shows every control but a break or a tab, a NEL and the backslash itself among them; names reach it as given ([0b150d3](https://github.com/gurinderu/craft/commit/0b150d30c9e960c51a5074468e961b5b48a9f248))
* arguments a hand-off garbled are a lost step, never the caller's refused argument; the gate's and publication's refusal records said ([e21dac8](https://github.com/gurinderu/craft/commit/e21dac8f6cb05bda11fc64cd36326cba2e17db26))
* **audit:** cap a form-rule finding kept in memory where the report reads it ([fb64a58](https://github.com/gurinderu/craft/commit/fb64a58bae2533a4b8ec248028beaa704b3fe53d))
* **audit:** cap form-rule findings at Medium, rate denied licenses irreversible, mark findings outside --path ([ba56ab3](https://github.com/gurinderu/craft/commit/ba56ab34f95ad76fa72aaf3e7a1c4cd592929f1e))
* **audit:** cap only a broken form rule, marked repoRule.form ([d75d926](https://github.com/gurinderu/craft/commit/d75d926f491ba7f57ab50acf2985d2218be598d0))
* **audit:** drop the memory re-cap, which no older finding reaches; test the kept list honestly ([0299bac](https://github.com/gurinderu/craft/commit/0299bac28436ee254ec6f733c39ddac37196a6ac))
* **audit:** hold a broken repo rule at Medium and mark findings outside --path ([4867272](https://github.com/gurinderu/craft/commit/4867272b4490c81d33bfc0dfae51bde9386a497b))
* **audit:** normalise a finding's path before the scope check, say truly what is verified ([1820b0f](https://github.com/gurinderu/craft/commit/1820b0fc47888b08ac05ff98d51ef0a1617ab4b5))
* **audit:** rate a denied license by its irreversible harm, not as a repo rule ([f5084db](https://github.com/gurinderu/craft/commit/f5084db7d474dcffad1d6ffc0f4a8230308c7700))
* **audit:** read --path and a finding's file lexically, opening no file ([6ff5d94](https://github.com/gurinderu/craft/commit/6ff5d946fab6668c9536c7c7f5d49c804150ce69))
* **cli:** a cut audit's answer says what its resume's recovery filed ([bb89ef3](https://github.com/gurinderu/craft/commit/bb89ef3a9f6811fd1070d7b075fd65d5db70560a))
* **cli:** a finished or red-gated audit's resume is answered by its status, not declined ([537c71a](https://github.com/gurinderu/craft/commit/537c71a13e3ea4e8370b80db6d700ce104442d6c))
* **cli:** a native driver's plain submit is refused on a run a recovery marked stopped ([abb0e7f](https://github.com/gurinderu/craft/commit/abb0e7fd2c62eb291b50a348705320c5604946c1))
* **cli:** a native resume naming no directory is answered as no such run, never recovered ([f6a4147](https://github.com/gurinderu/craft/commit/f6a4147e172989431023fe607a64cdcbcb0b82d5))
* **cli:** a native resume refused having taken nothing is answered as refused, whatever refused it ([893f4dc](https://github.com/gurinderu/craft/commit/893f4dc8a8a9fea3ba560017d1984d4485dc4bea))
* **cli:** a native resume refused outright is answered as refused; a busy step writes nothing into the run ([297ff24](https://github.com/gurinderu/craft/commit/297ff24183048a5ba3acd4dab2eb783a0b127cc2))
* **cli:** a native review resume of a directory with no run is refused before any step ([cef82a9](https://github.com/gurinderu/craft/commit/cef82a96ca546f21ed9a8c4249d3acd506378b36))
* **cli:** a native review's lost resume is recovered through craft review recover's own code ([7dd9eb8](https://github.com/gurinderu/craft/commit/7dd9eb8d6e114d14330e5fb1cd4356eacfcb1e5d))
* **cli:** a native run another process holds exits 75, and its callers read it as busy ([d0050d9](https://github.com/gurinderu/craft/commit/d0050d9b5633dd0d1ce38c45c4dd5d494ddd7dd4))
* **cli:** a native step another process's lock kept from running is tried again, never recovered ([d73cfae](https://github.com/gurinderu/craft/commit/d73cfae3f0dd9a79a86bfb6322c43d80dd248c90))
* **cli:** a native submit refused on a marked run files the recovery's stop again, once, and says what came of it ([7fc35c4](https://github.com/gurinderu/craft/commit/7fc35c404fb19ae9f9789b426803cf4f48e6cb87))
* **cli:** a record the store finds filed under its own identity is said found, at the lock too ([e916292](https://github.com/gurinderu/craft/commit/e91629262fcfb57dde4580b22362d1554d92a993))
* **cli:** a recovery another process holds the run from is busy, not of unknown completion ([14d86bc](https://github.com/gurinderu/craft/commit/14d86bcb3283093219784f4e1fd86a6ab7ca653f))
* **cli:** a recovery that finds the run marked names its own cause in the mark ([b52354f](https://github.com/gurinderu/craft/commit/b52354f10bf177e78110f8a8ac2ad7cff0e8e438))
* **cli:** a recovery whose run's completion is unknown names what it could not have, the lock or the status ([8033596](https://github.com/gurinderu/craft/commit/8033596027dca6b6dbcaf7a3d7bfad9b62996aca))
* **cli:** a refused native submit files a recovery's stop again under its own hold, for the cause the mark names ([0705970](https://github.com/gurinderu/craft/commit/07059700654ce4674e91dd6e170980f51ad26f9d))
* **cli:** a refused resume, a segment moved past a stop and a kept identity name each stop apart ([65f72e8](https://github.com/gurinderu/craft/commit/65f72e8ddad1dc6c359d26547fa7b6036e8e58db))
* **cli:** a resume naming no run directory says so for a file or an unsearchable path too ([2ee021e](https://github.com/gurinderu/craft/commit/2ee021e61694c94476edb7eca5f142ff681b46fd))
* **cli:** a review resume that failed on a file or opened a filing segment is recovered, not declined ([3d19102](https://github.com/gurinderu/craft/commit/3d19102163423e4b65c4314cc5af4d6f82383e05))
* **cli:** a review stop is named by its segment, kept from its opening, and a finished record by none ([068d910](https://github.com/gurinderu/craft/commit/068d9108719fef4f5f5b27a143ef5e756bbd6fbb))
* **cli:** a review's stop files under its identity, so a late retry of one that landed is said filed already ([dd74bd5](https://github.com/gurinderu/craft/commit/dd74bd59591b78bd268fd70e058373032554af5a))
* **cli:** a round's notes the native driver keeps are set aside, so no step holding the run forgets them ([35901bf](https://github.com/gurinderu/craft/commit/35901bf5a3a459ce82d8a89e20764246dac0695e))
* **cli:** a set-aside file a step cannot read is decided as it is read, kept and named by every step ([3fc099a](https://github.com/gurinderu/craft/commit/3fc099a5f08b617f3ea09b0557347fcb761b0aab))
* **cli:** a set-aside run is keyed by task and agent, filling a held run that had no outcome ([1519340](https://github.com/gurinderu/craft/commit/1519340b5f09d5d3bc0a0ffdad05d84a2d692fc3))
* **cli:** a step another process held the run from prints a busy line and exits 75 ([744c1b5](https://github.com/gurinderu/craft/commit/744c1b5ef8c63ba88ecd550ce091c2aed53de47a))
* **cli:** a step takes one snapshot of what is set aside, and keeps what it cannot read ([6f4d5db](https://github.com/gurinderu/craft/commit/6f4d5db92d18693ce6c438912fca26a65d96cd99))
* **cli:** a stop an earlier build named keeps that name through the unnamed-segment path ([55ff0bc](https://github.com/gurinderu/craft/commit/55ff0bc48b59ec220c4a91cf65772c3d4080f1a4))
* **cli:** a stop's filing that says why it filed nothing is not said lost for a mark lost beside it ([bff9bc5](https://github.com/gurinderu/craft/commit/bff9bc50e1ede697984533ed26906f164a56db85))
* **cli:** a stopped part whose record did not land is not told a resume files it ([8d5dc90](https://github.com/gurinderu/craft/commit/8d5dc9039c96ce7d5a1922f8319fa09b22c0314f))
* **cli:** agent and host text reaches the terminal and reports plain; --host-bin is saved where the run's tasks start ([ebcab21](https://github.com/gurinderu/craft/commit/ebcab21eac43f1614bfb51bc18fabd9de5e4f13b))
* **cli:** an unread set-aside file that cannot be renamed back fails the step; asides only add, in written order ([8b0ac78](https://github.com/gurinderu/craft/commit/8b0ac78c383cf47ed70d6f0dc20b013ccc75a1ce))
* **cli:** craft review comment and craft &lt;kind&gt; unfinished save the run's state under its lock ([fe1d254](https://github.com/gurinderu/craft/commit/fe1d25449231ca27f30265d7188ad35ff3bfba58))
* **cli:** every kind's start refuses notes set aside, and its refusal says what to do ([b5789bf](https://github.com/gurinderu/craft/commit/b5789bf559645c1056f9efc8f0ccdfbfc240d839))
* **cli:** every run command takes its exit from the loop it drives, the busy exit included ([fde6889](https://github.com/gurinderu/craft/commit/fde68897bc39e8f51fe3ce91f22edece8c13723a))
* **cli:** only a directory that exists without a run is refused; a missing one is said as before ([773243d](https://github.com/gurinderu/craft/commit/773243d77fad36e1d799bfa83aa108b3ec1c9904))
* **cli:** recover a native driver's lost step under the lock it failed holding ([32dae2e](https://github.com/gurinderu/craft/commit/32dae2e91f091905bfb6a516c9d556c4ac4736e6))
* **cli:** the refusal of a plain submit says a recovery marked the run stopped, in words that fit every driver ([ed7d9ea](https://github.com/gurinderu/craft/commit/ed7d9ea2323c6808009d6f52483c2074d80b058b))
* **codex:** a PR's review threads fetched as GraphQL reviewThreads, resolved and outdated ones dropped, each with its title and a severity the session estimates; the triage command's test refuses any --pr ([72ccd6d](https://github.com/gurinderu/craft/commit/72ccd6d76112c381fda291c0cd18cdd08365c969))
* **codex:** each PR thread's title unique by its thread and outside code fences, a thread with no comment skipped; the tests pin the fetch and refuse --pr anywhere in codex-triage ([2af5b79](https://github.com/gurinderu/craft/commit/2af5b79ac7955858720675b32f2698899af86b89))
* **codex:** the triage keeps each open thread its own finding by its id, so the titles drop their tails; with an MCP store it takes --no-recall and --recall-degraded as the review and audit do ([ecebf16](https://github.com/gurinderu/craft/commit/ecebf16d4ccb341c53ca361549b05e36dc93277f))
* **codex:** the triage takes a PR's review threads as a report the session fetches, since Codex's agents have no network; resume after a cut-off call; OpenCode's memory wording restored ([befb7ab](https://github.com/gurinderu/craft/commit/befb7ab6aca56bda58d7451b519b43187c54c694))
* discovery hands out no reviewer another agent file of its name lets edit, with or without the reviewer's allowed list ([933ab87](https://github.com/gurinderu/craft/commit/933ab87aed008a605a0ab2e3ac7de8d821875100))
* **engines:** a busy submit's round observations are set aside for the resume, not lost ([425bf3e](https://github.com/gurinderu/craft/commit/425bf3e707429e998924c8becd7a3402cad11c7e))
* **engines:** a busy unfinished filing says the holder's record or a later resume files what the stop leaves ([a4f87fe](https://github.com/gurinderu/craft/commit/a4f87febbd9d4c9975b3c6583978cd52ef785db5))
* **engines:** a review held from its brief recovery says its first ask may have filed and marked the run ([6556558](https://github.com/gurinderu/craft/commit/6556558eb631ab31f3b408ffe88b3caf24c4288b))
* **engines:** a review's brief recovery another process held the run from is answered busy ([d4e2ae6](https://github.com/gurinderu/craft/commit/d4e2ae6fd784680b666f58e72749f9fa0becc854))
* **engines:** a step another process held the run from is answered busy, never recovered ([506fb9f](https://github.com/gurinderu/craft/commit/506fb9f0fb8751bcdc6a7bc93f1c84ca080499d2))
* **engines:** an unfinished filing another process held the run from is said not filed now ([04902ca](https://github.com/gurinderu/craft/commit/04902ca468f14cc16c4637eb05022751ba600957))
* every answer, report and held-findings file is written plain as a backstop of its sections ([a7d1d33](https://github.com/gurinderu/craft/commit/a7d1d33833fa60250494717c46a76aa46b29e0ed))
* every error reaches stderr plain, and a refusal shows an unknown name with each character past printable ASCII escaped ([2c47435](https://github.com/gurinderu/craft/commit/2c474359e0135f2a1c27dc9d0ab7d0630494a11a))
* every progress line is logged plain, line by line ([68df183](https://github.com/gurinderu/craft/commit/68df183025ceba6220037f24877744b0ccf9d053))
* every resume line of a binary-driven run names its latest command ([ffe0ffb](https://github.com/gurinderu/craft/commit/ffe0ffb25ade2a8fde2cdde2d8d1447ee4738a7f))
* **hook:** name the craft version a release's review ran on in the retro offer ([3b415ca](https://github.com/gurinderu/craft/commit/3b415ca25db5ba3659415a164c1c77781e403643))
* **hook:** offer a release's review whatever craft version filed it ([ce2f8c6](https://github.com/gurinderu/craft/commit/ce2f8c636ee143dbab3cb2a2bd9ad099659f2062))
* **init:** keep git's cause and name no empty root when craft's own project cannot be named ([9e97bd3](https://github.com/gurinderu/craft/commit/9e97bd3d63a53deb9c21605f8ef00185bc3c1ce1))
* **init:** name why craft's own project could not be named, and pin the cut listing and the profile contract ([1e6d9f9](https://github.com/gurinderu/craft/commit/1e6d9f9c26b4a32e84c8c711ec02324667f442eb))
* **init:** recognise craft's own code-graph project on a review worktree ([ed93651](https://github.com/gurinderu/craft/commit/ed936515923d4275e9f0a3e851034c0d73d9e7ed))
* **init:** recognise the code graph the review indexed on its own worktree ([295f4f2](https://github.com/gurinderu/craft/commit/295f4f226b378404412982d484c6daa9cb4c6a1e))
* name an opencode task's reply words and a could-not-look answer apart in the run summary ([f28fed6](https://github.com/gurinderu/craft/commit/f28fed6e5583a3c58bff0edebecd440c666e3374))
* **opencode:** a backslash a backquoted part escapes is kept, never read as an escape again ([78bd7bc](https://github.com/gurinderu/craft/commit/78bd7bc078bc46e27f0e7687cd9c76b98f94af42))
* **opencode:** a busy review is titled busy, and a busy run is said by what happened ([4e3e357](https://github.com/gurinderu/craft/commit/4e3e357ed7223d19242b592489183ba544970101))
* **opencode:** a command naming the task's file by a quoted path with a space names it ([2bc10c3](https://github.com/gurinderu/craft/commit/2bc10c31457db1cf8709cd9d86421d91d6247a83))
* **opencode:** a command substituted inside double quotes is read whole, its quotes its own ([f30515d](https://github.com/gurinderu/craft/commit/f30515d72c50d3a9ed50f8811bf24db88efcf3b8))
* **opencode:** a denial carries where its tool uses ran, and its words are pinned ([d84faea](https://github.com/gurinderu/craft/commit/d84faea25cdede2c229eb9429e1e408737b3b509))
* **opencode:** a file named after the task's own is not its own ([fc6bf9f](https://github.com/gurinderu/craft/commit/fc6bf9fc448ce767147ed72b8f6bd908faa0620f))
* **opencode:** a quoted name that opens with the task's file is another file ([56eaeba](https://github.com/gurinderu/craft/commit/56eaebabdcc3839ff5b7a7b7cb47aff27fb33d63))
* **opencode:** a refusal names the task's file inside a command it runs ([dec8250](https://github.com/gurinderu/craft/commit/dec82505bf61581363d5c8826f129db93ebd08e6))
* **opencode:** a refusal of the task's own files is judged by the file its target names ([3bb92e9](https://github.com/gurinderu/craft/commit/3bb92e900a29d5159ac50f65edf5d21fce88f364))
* **opencode:** a refusal's quoted path glued to a flag, redirected or backquoted names the task's file again ([cd311e5](https://github.com/gurinderu/craft/commit/cd311e560752c448eaed85ea4fff7674e8b6dfad))
* **opencode:** a refused run is "could not look" only when the refusal targets the task's own files ([a4f6429](https://github.com/gurinderu/craft/commit/a4f6429f9d9ebef0708723ceb7875183515e3486))
* **opencode:** a shell after a quoted backquote reads its command string again ([f0c94d4](https://github.com/gurinderu/craft/commit/f0c94d4998fc1b55c606182bbdc5b1231f553eb9))
* **opencode:** a shell runs `+c` as `-c`, and one inside backquotes is left to the split ([ca04462](https://github.com/gurinderu/craft/commit/ca044621aa4f021e5d64919eb72a455c4fc17330))
* **opencode:** a shell's command string past its options, and a shell run in unquoted backquotes ([4fcc2c5](https://github.com/gurinderu/craft/commit/4fcc2c5588b3d30ef1d318ddb3502b058e900548))
* **opencode:** hand craft's own agents their brief inline and fail a denied run as could-not-look ([db42ea9](https://github.com/gurinderu/craft/commit/db42ea9b31c602024f508e98058bea39e6d6a4b1))
* **opencode:** judge a refused run by what it was refused, say an answer despite refusals degraded, fence the inline task ([08e3171](https://github.com/gurinderu/craft/commit/08e317194b1f9353a131cb9f0e96fce48f787ec8))
* **opencode:** one degraded note per refused tool use, not one per task ([e664e68](https://github.com/gurinderu/craft/commit/e664e6891f3f04c2c1c459ffb193d15454813fa7))
* **pi:** a resume carries the flags its run started with; a blank recall-degraded is refused before the binary ([bf13933](https://github.com/gurinderu/craft/commit/bf13933669f12137b038ee697822c04331eeb9fe))
* **pi:** a resume line carrying the flags its run was driven with names them as tool arguments ([dfdf0ba](https://github.com/gurinderu/craft/commit/dfdf0baafdf35fed0399cca1fa7f04d0a61bfc26))
* plain names and drops the remaining invisible format characters, keeping those text needs ([63c4c9a](https://github.com/gurinderu/craft/commit/63c4c9aacd6875411fa40afd2124954438dad9ad))
* plain reads an escape that cuts a control string short, stops an open one at its line and drops invisible format characters ([cee6415](https://github.com/gurinderu/craft/commit/cee641529d18c21e43b3033d37c070f4bcc03fa5))
* refuse a launcher's records holding an unpaired surrogate by name, never drop them as null ([2b4cb53](https://github.com/gurinderu/craft/commit/2b4cb53d7b2af8201494ad204e30664dca12f3c3))
* resume a binary-driven run by its own command, in the plugin root it started with ([9660613](https://github.com/gurinderu/craft/commit/96606138b8c0907ce247c44cfd7a55502fe1f59b))
* **review:** a delta round defaults to light depth without the repo's reviewers ([fc29f03](https://github.com/gurinderu/craft/commit/fc29f034a9f5482b382ba8e3825dc780f5bea756))
* **review:** a delta round defaults to light depth without the repo's reviewers ([813fb08](https://github.com/gurinderu/craft/commit/813fb0806aeef3245fc99c63bf5fcd6368f7937a))
* **review:** a shared check's finding goes to its owner however its file is spelled, a stop included ([5d13489](https://github.com/gurinderu/craft/commit/5d13489d7a529866f5d6c7e04df36c659689ea96))
* **review:** a shared check's finding is read from the repository's top when the run starts below it ([f7eb02c](https://github.com/gurinderu/craft/commit/f7eb02cd236dd0d135be9903fa39ce4a82e332ae))
* **review:** a shared check's relative path is read from where the run started, then from the top ([c529d32](https://github.com/gurinderu/craft/commit/c529d32a8829d58a427fa1e1f337e5036b9be216))
* **review:** a shared file no other profile takes keeps riding on unit batches ([c9bd97b](https://github.com/gurinderu/craft/commit/c9bd97b63d9af2a9d10bbe438cbd7c050416811c))
* **review:** a shared file past the riders' cap that no profile takes is partitioned, not dropped ([97eaa8c](https://github.com/gurinderu/craft/commit/97eaa8ce32bd37ed8ecd350c442c92180d95dc9a))
* **review:** call the merge's tags tags, not release tags ([f14fb17](https://github.com/gurinderu/craft/commit/f14fb17d78534fa03ad0f440a06599fe3626f7b0))
* **review:** check every profile's own lenses before any merge, and refuse a lens naming no id as that ([f6d5ffa](https://github.com/gurinderu/craft/commit/f6d5ffa5052c262766d50c8185ff0268101d42cf))
* **review:** cut a light plan from its full plan with no fallback, and read a change of only tests with the tests lens ([910a7ff](https://github.com/gurinderu/craft/commit/910a7ff89576e152a6d4376809e14a49a66ed6b6))
* **review:** decide the light fallback once the plan has had its last say ([2bf1247](https://github.com/gurinderu/craft/commit/2bf124719e3abcb1e766b7c05161452fa63b96c9))
* **review:** fall back to the scoped roster when a light plan keeps nothing beyond the always lenses ([8613170](https://github.com/gurinderu/craft/commit/8613170de46925449f2c792abe49ad8847f5303e))
* **review:** give a check over several profiles one memory block over all their files ([8f3b3f4](https://github.com/gurinderu/craft/commit/8f3b3f4dcc18f8feb6939bda5de758610be07601))
* **review:** judge a lens's set-aside at its capped harm, and refuse one verification could raise ([b84e707](https://github.com/gurinderu/craft/commit/b84e707e8efb42f6aba0339dbbfdf90edd7c2916))
* **review:** judge a lens's set-aside at its filed severity, as the look before verification does ([7d408c3](https://github.com/gurinderu/craft/commit/7d408c3936ad31840d0062cfabfa90a9d6497315))
* **review:** keep the always lenses that read a data-only part a light pass skipped ([cf429f4](https://github.com/gurinderu/craft/commit/cf429f4fc89a1d4b6f4d4e067b356eb1143aecc0))
* **review:** leave a lens's rule cover unstamped, so the next round asks the rule judge ([0209dae](https://github.com/gurinderu/craft/commit/0209dae34712e1858ea45d0af14a2e00d9df5946))
* **review:** leave only PYTHONPATH and PYTHONHOME out of semgrep's environment ([aeac1c1](https://github.com/gurinderu/craft/commit/aeac1c19254d75b178ef86feab366c4e02134e42))
* **review:** mark a release only on a pull request gh says is the repository's own ([191570d](https://github.com/gurinderu/craft/commit/191570d959f5aea25b06a3668d181875acbb44da))
* **review:** no data or project configuration rides on a unit batch ([74c8b95](https://github.com/gurinderu/craft/commit/74c8b958d734153bb2663d7b291e1c9d00d11658))
* **review:** pin strict mode's automatic lens in the light fallback, and drop its checks no plan reaches ([1e7fbe4](https://github.com/gurinderu/craft/commit/1e7fbe48641636417a6d7a521a671ce9d6c46137))
* **review:** plan the correctness lens always for Rust and Nix, as for the general profile ([24add51](https://github.com/gurinderu/craft/commit/24add51497a162a55fdc675fe741bb423a2a7b83))
* **review:** read a record's history from the merge its scope check found, every probe bounded ([7d14795](https://github.com/gurinderu/craft/commit/7d14795122418798e7524c3005c300f45742d0fd))
* **review:** run semgrep without the caller's Python import redirections ([8621ea2](https://github.com/gurinderu/craft/commit/8621ea2e8b2c6be9c69abefbe28bf6ab19a6e066))
* **review:** run semgrep without the caller's Python import redirections ([4550962](https://github.com/gurinderu/craft/commit/4550962630e47051c1d00a61d5ca82e563c47a03))
* **review:** scope a refinement by the globs its profile inherits, and refuse a lens named twice or a replace that is no boolean ([6764b4c](https://github.com/gurinderu/craft/commit/6764b4cb1f109ec015acd8cd4b359fb2d4f4b20a))
* **review:** slices weigh only their own lines and leave no shared file unread ([679782b](https://github.com/gurinderu/craft/commit/679782b357b5b46df766777430e7784dae2517cc))
* **review:** take a lens's set-aside only on a record handed to the lenses, over a finding in its scope ([019f6d0](https://github.com/gurinderu/craft/commit/019f6d006fc366519336092712d46f496b1c5bc1))
* **review:** take a lens's set-aside only on a record its own prompt showed ([5afcdd3](https://github.com/gurinderu/craft/commit/5afcdd376a550bf20cd3a021da9ea1e47a00f0c9))
* **review:** take no metrics lens into the light fallback without a metrics index ([d60404e](https://github.com/gurinderu/craft/commit/d60404e67689befe5bc7f9883deeb47783ad310e))
* **review:** the profile's own manifests take the riders' places first ([0b3db82](https://github.com/gurinderu/craft/commit/0b3db822216a58454188bf1dcfad1d6788b4b2f5))
* **review:** weigh a unit batch by its own changed lines, not its dependencies' signatures ([314f669](https://github.com/gurinderu/craft/commit/314f66950360109a5d3088fbac281dad313b8600))
* **review:** word a failure to name craft's own project as the git directory it could not read ([5fc2b56](https://github.com/gurinderu/craft/commit/5fc2b56db06f181bcf1398256acae483e6395a20))
* **run:** compile CRAFT_PACE_BACKOFF_MS's read out of a release build, and hold both builds to it ([f96bed6](https://github.com/gurinderu/craft/commit/f96bed609ae6a603a847a74a9869f1e0b8e6741f))
* **run:** read a rate refusal from the host's own error words, never the agent's output ([f66ccec](https://github.com/gurinderu/craft/commit/f66ccec6af256a5a1d2379f2576ee1b33aa6294b))
* **run:** read a wait with spaces between its units, past a bare retry before it, and past milliseconds no wait holds ([4f2d7d9](https://github.com/gurinderu/craft/commit/4f2d7d9599766777f96f4e692c0d43e77d990ef5))
* **run:** read a wait written as 1m30s, and say pi's no-event output among its own words ([e1b511f](https://github.com/gurinderu/craft/commit/e1b511f20b936567c5a7350ddde4ec26c178a055))
* **run:** read Codex's in-stream rate refusal and the wait its message names ([87b016b](https://github.com/gurinderu/craft/commit/87b016bcbc00265902b8b0f25cde2ca6de539235))
* **run:** read CRAFT_PACE_BACKOFF_MS in a debug build alone, in the one place that builds the pace ([4e9c8e0](https://github.com/gurinderu/craft/commit/4e9c8e0960dde401aee5a0d6cc1c2bba5eecfd9d))
* **run:** read pi's refusal from its error event and Codex's from its own 429 shapes only ([f376e99](https://github.com/gurinderu/craft/commit/f376e990af3a34fc11f7f89dd92b9f1418d6ee7e))
* **shared:** read the resume line with literal regexps, the host compared after the match ([e9d7735](https://github.com/gurinderu/craft/commit/e9d77359b08b3efee4935b88fdcfecd57ae67b65))
* **skills:** addressing-findings passes {repo} to gh's GraphQL query ([fc2f06e](https://github.com/gurinderu/craft/commit/fc2f06eafab7c81dfee200aed0436b12af861fc6))
* **skills:** pass {repo} to gh api graphql in addressing-findings ([03901ba](https://github.com/gurinderu/craft/commit/03901ba998e81298012b63d1594ebfc5d5b0d342))
* tell a Workflow task agent its handed-back report is never read ([e4a9eb3](https://github.com/gurinderu/craft/commit/e4a9eb327e79f93f2a80ce584825d96566dfa4b2))
* the allowed list is the composition of the repository's reviewers too: a listed one runs when the project declares it, one it lacks is a gap, and what the list cut is always named ([f64b7b6](https://github.com/gurinderu/craft/commit/f64b7b6592874da2859b6baee99d60bc88c5664e))
* the answer renders the verdict line, the stop and what gh said of the PR comments plain ([9e9b05b](https://github.com/gurinderu/craft/commit/9e9b05bbd0aa849ec632a01481526add46fc8da8))
* the answer's memory part lists what the records did from its data, not by searching rendered text ([2aba5b6](https://github.com/gurinderu/craft/commit/2aba5b607e1fde9bc0e8cf8e70d18fa45e14da11))
* the audit report renders its gate line plain ([9abd7f3](https://github.com/gurinderu/craft/commit/9abd7f3d4f91c56eb3fcd23383d6b17570116fe6))
* the could-not-look reason the submit reads is plain, one normalisation shared with the driver ([230daf0](https://github.com/gurinderu/craft/commit/230daf071027a3661ed055eb3d8a02e368b39df8))
* the memory part of the report and the answer is rendered plain ([8d68998](https://github.com/gurinderu/craft/commit/8d689987cc4714309f31b501b434854aa0c6edf4))
* the report renders the gate, the seam pass, unit mode, the extra lenses and the memory line plain ([927f743](https://github.com/gurinderu/craft/commit/927f743d4a8526bbd98725169ce8f941beec5924))
* the repository's reviewers running alone that all die stop the run resumable, one dying beside another is said with what it wrote, and a listed one the project lacks is never handed out ([d72bc80](https://github.com/gurinderu/craft/commit/d72bc8018e17eb713752ff6994c6431f709c6e2d))
* the repository's reviewers running alone that die whole again on the resume of their stop end the run incomplete, and the list's note names the agent-file check ([b67c437](https://github.com/gurinderu/craft/commit/b67c43742e5873cce3c034790d22213e58855dd7))
* the repository's reviewers running alone under the allowed list that die are said not run, never a stop of the run ([e0334a5](https://github.com/gurinderu/craft/commit/e0334a56127a2efba89442eafc149c13a48cd5e1))
* the resume rewrite and the argument-list check typecheck in their programs ([9e2fcc2](https://github.com/gurinderu/craft/commit/9e2fcc2a31491221992f3eac67deddfda79fdc4a))
* the review answer's memory part, a cut audit's lost writes, the cut lenses, a finding's severity and lenses and gh's compared error are plain ([e9aa8e0](https://github.com/gurinderu/craft/commit/e9aa8e0e83e1f1270361538e7f42ed6dcd792ec1))
* the review report renders its doubtful findings, gh replies, notes, not-run lines and coverage gaps plain ([4c063ee](https://github.com/gurinderu/craft/commit/4c063ee6ab4a9da1b720435495ed2c9a8a4b230a))
* the review, triage and audit answers say why they stopped and what agents wrote plain ([d7fa9fa](https://github.com/gurinderu/craft/commit/d7fa9faaa4b2d4db43307fb333bd473c17c56480))
* the start's composition line names only the lenses the allowed list names ([5c539b9](https://github.com/gurinderu/craft/commit/5c539b99ad275dcabb4a0e9903029eb9428706eb))
* the step's memory part holds its tool titles plain for every driver ([f6b6c9e](https://github.com/gurinderu/craft/commit/f6b6c9e0a7572ec08f15d1d97ea27dd40ddf8e44))
* **triage:** a thread already kept takes its own copies, never a twin without one ([e99c0d9](https://github.com/gurinderu/craft/commit/e99c0d92a76c4dcadcf3f34efe619a50a6544301))
* **triage:** gather a PR's open review threads, one finding per thread ([43b5a60](https://github.com/gurinderu/craft/commit/43b5a6095bbc701ffbdea2526d72fbc78aefca6f))
* **triage:** give a thread's finding its own id, whatever else the batch holds ([2f8ba93](https://github.com/gurinderu/craft/commit/2f8ba93c1ae12eece874d2e415b7ce7307e12c8f))
* **triage:** hold the registered OpenCode tool to its recall arguments and say one memory rule ([c68339f](https://github.com/gurinderu/craft/commit/c68339f5ce6c628cb7cff5db228eedca060d2cba))
* **triage:** never fold two PR review threads into one finding ([0ff5ac0](https://github.com/gurinderu/craft/commit/0ff5ac0e329e0ab45efe010494e20f7a102e3fd4))
* **triage:** never fold two review threads into one finding ([0d34f5c](https://github.com/gurinderu/craft/commit/0d34f5c2c9e8c221c34887259dc85e1d1760f54f))
* **triage:** two different review threads are never repeats of each other; the Codex skill finds a thread by its title's tail; its tests catch any given --pr, a REST fetch over continuations, the fence skip and the fallback ([8b17581](https://github.com/gurinderu/craft/commit/8b175816480221e21576a981b1bf3a7835c95fa4))
* under the allowed list the seam pass runs only when the list names the contract lens, else it is said cut ([e4040f6](https://github.com/gurinderu/craft/commit/e4040f6006c9d5d8a497e95ae9d49276b3bedf73))
* under the reviewer's allowed list a reviewer discovery picks runs only when no agent file of its name can edit ([76d7fbb](https://github.com/gurinderu/craft/commit/76d7fbb49a29447d6e81784fd93e1a083165524a))
* what a failed opencode command wrote is said plain ([482467b](https://github.com/gurinderu/craft/commit/482467bdecdaeb83b540fa876d441c487d449169))
* what an agent wrote reaches the run's answer and log without its escape sequences ([b3e42bc](https://github.com/gurinderu/craft/commit/b3e42bc863cd37e7803cfeb47b4defca43594051))
* why an audit dimension did not run is rendered plain ([cddd95e](https://github.com/gurinderu/craft/commit/cddd95e51ca04c3c82d93320bc70400592208709))
* **workflow:** tell every task its answer file is the only answer read ([c1bae13](https://github.com/gurinderu/craft/commit/c1bae1331c7175925ab8e031e2e3b19600abf5ff))


### Reverts

* **triage:** the repeat check back to trunk's; the Codex skill answers each thread the triage folded as a repeat ([7a589e9](https://github.com/gurinderu/craft/commit/7a589e9a2bd58bc85269f2fd98b13599971bee5e))

## [0.62.0](https://github.com/gurinderu/craft/compare/v0.61.0...v0.62.0) (2026-12-01)


### Features

* add audit Rust coverage and contracts dimensions ([d5fc2b2](https://github.com/gurinderu/craft/commit/d5fc2b27330519c9925615ae6d19b2e381a494b7))
* audit workflow and craft:audit skill driving `craft audit` ([e248724](https://github.com/gurinderu/craft/commit/e24872420a6e26396e7fc5545c0b5ff1bfcdb231))
* audit workflow and craft:audit skill driving craft audit ([8a1cde8](https://github.com/gurinderu/craft/commit/8a1cde8c447ce007f8795d90f9c9361ad186ae86))
* **audit:** language-independent and Rust dimensions over the whole scope ([4fc5941](https://github.com/gurinderu/craft/commit/4fc59416515ae24f74247aec5ccc607223105017))
* carry decision memory through whole-project audits ([f73fa85](https://github.com/gurinderu/craft/commit/f73fa85c1844c6e09390815258ba3b4539903f7f))
* **cli:** live tree of runs and agents, history with host identities ([0bd6d2d](https://github.com/gurinderu/craft/commit/0bd6d2d845c26d3c07ed4435c0cde3e0f3e0bb09))
* **cli:** live tree of runs and agents, history with host identities ([b3e4047](https://github.com/gurinderu/craft/commit/b3e40473d3938e7d2d1cfc97d861e953867b88f5))
* craft audit — whole-project audit as the step protocol's third kind ([975c8a7](https://github.com/gurinderu/craft/commit/975c8a78109b7b31563367dbc27b9cee095658a9))
* craft audit run drives the audit through the shared host driver ([45ceaa8](https://github.com/gurinderu/craft/commit/45ceaa83b69ded58e17be7e42eb48a4a7f76c53e))
* craft audit run drives the audit's steps through the shared host loop ([11af112](https://github.com/gurinderu/craft/commit/11af112b204361cd93ac454b8823b1810c507d59))
* craft audit start | submit | status, the whole-project audit as the step protocol's third kind ([2f64ed3](https://github.com/gurinderu/craft/commit/2f64ed350422398c29f901b4cf40aac8f3b7203e))
* craft init offers and writes the [project] properties ([2c233a5](https://github.com/gurinderu/craft/commit/2c233a5202569c1c968e2fe3ad96e0b041936266))
* craft init offers the [project] properties from the repository's files and writes them on the reviewer's word ([c0888df](https://github.com/gurinderu/craft/commit/c0888df7aa23fd783dadd6ad7a7af51358b9359f))
* craft runs retro prices each kind by the usable cost ([d43e7ed](https://github.com/gurinderu/craft/commit/d43e7ed9c7de71c90a4103a408b25b7259d10c06))
* craft runs retro prices each kind by the usable cost, a run filed in parts by its shares summed once ([29f8df1](https://github.com/gurinderu/craft/commit/29f8df1df2e19709ef9e93524d2065be36c207af))
* craft runs retro takes the runs ls filters and sums the runs by kind ([8f754a6](https://github.com/gurinderu/craft/commit/8f754a601324ba719d029826df29373ff06d18c7))
* craft runs retro takes the runs ls filters and sums the runs by kind ([8557893](https://github.com/gurinderu/craft/commit/855789347c8238dbbcecfce8b2a907ce1f1a1a05))
* craft runs retro, hooks and round-pairs carry the whole run-store report ([c5680eb](https://github.com/gurinderu/craft/commit/c5680eba4df4e0d5f8648635ef40a5cf81f51fb9))
* craft runs retro, hooks and round-pairs replace the JS run-store report ([cb2d1f2](https://github.com/gurinderu/craft/commit/cb2d1f22288e7b14488e4b949611b392b52069f6))
* drive triage through the native step protocol ([89d98e9](https://github.com/gurinderu/craft/commit/89d98e9fe66a8b40d389304ebb2ac3a0b62c8410))
* **hook:** refuse a PR reply whose head carries fix commits no craft review read ([6c8df2e](https://github.com/gurinderu/craft/commit/6c8df2e3ded89e44a32eea66fe02580181f4b7b0))
* **hook:** refuse a PR reply whose head carries fix commits no craft review read ([bbb9fc3](https://github.com/gurinderu/craft/commit/bbb9fc3c6e38f50f9b716262e9cad8e82df85aa7))
* link ~/.craft/current to the newest cached craft binary ([0fb80c4](https://github.com/gurinderu/craft/commit/0fb80c4298e089cfaf3cfbde074d18120b6049d8))
* link ~/.craft/current to the newest craft binary run or fetched ([41e846b](https://github.com/gurinderu/craft/commit/41e846b397b3fa41d2c7575a342039b80557d1b0))
* OpenCode audit and triage run on the craft binary ([d93ede9](https://github.com/gurinderu/craft/commit/d93ede94e8c3debdfcf086b672ba330524b69862))
* OpenCode's triage and audit run through the binary ([2cb401d](https://github.com/gurinderu/craft/commit/2cb401d76c0c3581e8db03a3a4bd16b606d2bace))
* **opencode:** run the review's tasks as child sessions on 1.x too ([cd4ed15](https://github.com/gurinderu/craft/commit/cd4ed15f04993cba9abe93e9c4350cbb6cd51d78))
* **opencode:** show review progress and child sessions on 1.x ([260a01b](https://github.com/gurinderu/craft/commit/260a01b79f885033050cb01e8f33541784766d7d))
* **review:** read the code graph of a whole project for the audit ([6523201](https://github.com/gurinderu/craft/commit/65232011c4f136b3f967ca7cc8a1a84a0f27184b))
* run triage through native host driver ([e79d102](https://github.com/gurinderu/craft/commit/e79d10219e7a666e447ef73c28763565fb3f3b63))
* **runs:** group unverified findings apart in runs recurring --unverified ([9ac5a4a](https://github.com/gurinderu/craft/commit/9ac5a4abafc9dd85cc474a8053079b926be00501))
* **runs:** group unverified findings apart in runs recurring --unverified ([3727044](https://github.com/gurinderu/craft/commit/3727044e34900e06eedcc78d7a21100b419da902))
* the audit runs the mechanical gate once over its whole scope ([4d3b756](https://github.com/gurinderu/craft/commit/4d3b7564111b14ce15fa400e19b6028ddf888dad))
* the audit runs the mechanical gate once over its whole scope ([865baae](https://github.com/gurinderu/craft/commit/865baaeefcac099e2f117d495010bee09ef9ef94))
* the craft:retro skill ([4415d89](https://github.com/gurinderu/craft/commit/4415d89ada650c3d1c724075d3a92d041004a83b))
* the craft:retro skill reads a repository's review runs into a profile proposal and a draft issue about craft ([6438137](https://github.com/gurinderu/craft/commit/64381378752fa913c64ef196f9a3f6a1bd2d31f8))
* the finished triage step names its plan file and the plan's summary or failure, not the plan ([9c4de99](https://github.com/gurinderu/craft/commit/9c4de9941790ebad7f082207ef012019202ba95a))
* the gate as a justfile run by cargo xtask ([e52c3b0](https://github.com/gurinderu/craft/commit/e52c3b032b0b957a054ac507e965825ae8efa9b1))
* the gate as a justfile, its runner and completeness check in cargo xtask ([dbb64ae](https://github.com/gurinderu/craft/commit/dbb64aee1b865edee59a638ce8307bd8262b0f5b))
* the review reads the reviewer's [project] properties — facts over the scout, risks only added ([1cf1879](https://github.com/gurinderu/craft/commit/1cf18793f57db62b131ea42ad560d1e1a133be68))
* the review reads the reviewer's project properties ([a729d36](https://github.com/gurinderu/craft/commit/a729d365b98a28e8ede8fd7d3420385617718361))
* the session start offers craft:retro once a repository's review runs call for one, and craft runs retro-done marks a retro ([6429171](https://github.com/gurinderu/craft/commit/6429171aa0b589a4ed1ea26334db312d259bd06b))
* the session start offers craft:retro, and craft runs retro-done marks one ([fcd5377](https://github.com/gurinderu/craft/commit/fcd5377d2f92daa748367e4b5bdcd86307d97c98))
* the triage-findings engine drives the craft binary's triage and names its plan file; the JavaScript triage logic leaves the delivery ([b7421af](https://github.com/gurinderu/craft/commit/b7421afa5d80d14e1005c220103fabb83bf24ab5))
* **triage:** run the triage steps natively with craft triage run ([45ff98a](https://github.com/gurinderu/craft/commit/45ff98ab34874363faf30dec72b747645c00259d))
* whole-project audit dimensions with decision memory ([be8dd63](https://github.com/gurinderu/craft/commit/be8dd6358d01fa9cfbd1200caa4cb45553b71b79))


### Bug Fixes

* --engine matches the runs the retro reports, and latest the run it stands on ([bef7fd6](https://github.com/gurinderu/craft/commit/bef7fd6087813746fe33f29c03920ff667e298b4))
* a delegated audit refuses prior decisions read from stdin ([6376679](https://github.com/gurinderu/craft/commit/6376679a3e93818382223e68a1845ee50caf6bd8))
* a directory glob covers its files, a refused rule file is named, a rename out of a security path counts; the properties tests prove each risk alone ([416edd4](https://github.com/gurinderu/craft/commit/416edd403549b32851116afd30ffdf74c4035707))
* a gate step is exactly npm run --silent &lt;script&gt; or cd cli && cargo xtask &lt;check&gt; ([18e44bc](https://github.com/gurinderu/craft/commit/18e44bc32e085cf56b2600d17e064145d7f03ed3))
* a note step never holds the round's submit ([ececd08](https://github.com/gurinderu/craft/commit/ececd0856639cd84bbc4f9bfe913a1ac62b7bfea))
* a recall that cannot reach the pinned store reads as not read ([39086b7](https://github.com/gurinderu/craft/commit/39086b76414e2eec0d7cf5a38cd3c22b791d5297))
* a recovered audit with work left names the lost step, and a refiling that hands out work leaves the run unfinished ([046ac77](https://github.com/gurinderu/craft/commit/046ac77e7902e5e8b5b70baba28d013744a777eb))
* a seed tool that did not answer leaves its gate track unknown and the verdict line names it with why ([1f7c24e](https://github.com/gurinderu/craft/commit/1f7c24e4532c58b6444338343611dc164c3a06fd))
* a seed tool that did not answer leaves its gate track unknown and the verdict line names it with why ([67ce2f9](https://github.com/gurinderu/craft/commit/67ce2f95bfbf595d5eea04edf00950b0e6046c3e))
* a seed tool that printed JSON with an error of its own leaves its gate track unknown ([2e114a4](https://github.com/gurinderu/craft/commit/2e114a481f9929b653b296443d9572c129c5ad85))
* accept lone dash string option values in matcher ([abb5497](https://github.com/gurinderu/craft/commit/abb5497af6b7a1aa21d94598c5fb632907873590))
* an --engine no key names, or no run but a versionless dead one matches, is refused ([e11affa](https://github.com/gurinderu/craft/commit/e11affa74a05bb144292e1f90c64503e62d72dbf))
* an audit says the step that failed in every answer, and reads work left one way ([282eee9](https://github.com/gurinderu/craft/commit/282eee9f7885e5793bc002bd0ccc864806fdb8f2))
* an audit says the step that failed in its answer, a refiling that hands out work keeps the usage limit, and a whole-project run lists its files once ([1541b51](https://github.com/gurinderu/craft/commit/1541b51fe866980950a684c00449ecc703c08c1f))
* an event queue asked to hold nothing holds one ([0bd0cea](https://github.com/gurinderu/craft/commit/0bd0ceaed82d58f49ec8c69e32038127118da5dd))
* analyze-runs drops retro marks at load, and tests pin the task subprocess's switch, the nested guard and the mark's exclusion ([7abf06a](https://github.com/gurinderu/craft/commit/7abf06ad6b0f8d0020c5b33533457c91bfe3736b))
* audit — a start option given as null beside run= is absent, not refused ([0d52809](https://github.com/gurinderu/craft/commit/0d528092460d94d0f19a431b82a18ef4e91bdc22))
* audit — name the plugin root to the start, keep the triage interop and pin the audit's delivery ([2235086](https://github.com/gurinderu/craft/commit/22350867e7441e74e3018933bc2144db552eaaf1))
* audit — read null as absent for every optional argument, and pin the triage start whole ([99cd99f](https://github.com/gurinderu/craft/commit/99cd99f7a703fca9660eeaddbac837f3aebd8d4f))
* **audit:** a dimension's partial answer no longer supersedes its earlier findings ([82d9423](https://github.com/gurinderu/craft/commit/82d9423a8f22ae141fd00aa2f48407a3e22f968d))
* **audit:** a finding memory set aside keeps no run open ([8ee4b7b](https://github.com/gurinderu/craft/commit/8ee4b7be64d5e2a978e7e70e78f4f5f50781c94e))
* **audit:** a resume onto a moved root renders its pending prompts again ([d042ed8](https://github.com/gurinderu/craft/commit/d042ed8fe5303458bb0f4df1dece4cea553b5e9b))
* **audit:** a saved craft root without skills is no known installation ([3e0b182](https://github.com/gurinderu/craft/commit/3e0b1820f1bb7f9e53e73a571caa42a13be3e23c))
* **audit:** a skill craft's own template names stays required ([5d964b7](https://github.com/gurinderu/craft/commit/5d964b71b641d3777d1cd9c4125006c447b25119))
* **audit:** bind only installed skills, refuse to dispatch without a root, rehome on resume, pool a dimension's latest answer ([6a84b35](https://github.com/gurinderu/craft/commit/6a84b35d25c946dbdf523a968e4bb7daf8887f22))
* **audit:** give dead code and test health no uncalled list over cut call rows ([cf6fbe0](https://github.com/gurinderu/craft/commit/cf6fbe0d699d7b346bed16485cb3067f7e3cdd1d))
* **audit:** hold an Approve at Warning for a profile whose lenses this craft cannot list, and count unread as the report does ([e123d4a](https://github.com/gurinderu/craft/commit/e123d4a085c56e7c9f388421392e65a926246d72))
* **audit:** keep Miri selected for unsafe after a // in a literal or in an unreadable file ([dbf9fdd](https://github.com/gurinderu/craft/commit/dbf9fddeeb5efed308959ef10a49bfd867339f82))
* **audit:** name unjudged findings by identity once memory has filtered them ([b1f2be9](https://github.com/gurinderu/craft/commit/b1f2be95430b52ebca872f1ef2e416b6b1601c4c))
* **audit:** name what a moved craft cannot run, and never promise a resume for it ([529cd5c](https://github.com/gurinderu/craft/commit/529cd5c98596f9060a0e655cd096bf42dfed07da))
* **audit:** read the survey's files without a symlink, a wait or an unbounded read ([c183f9f](https://github.com/gurinderu/craft/commit/c183f9f5c6c66b64e50dfa16c43e866558d44b37))
* **audit:** the unsafe scan skips block comments and reads raw C strings ([42e6e7a](https://github.com/gurinderu/craft/commit/42e6e7a988709172ff1c36ef13f13c4063d1f603))
* **audit:** verify set-aside findings in a pass and fail tasks a moved craft cannot render ([bf3a572](https://github.com/gurinderu/craft/commit/bf3a572e883e9fcb1f97b15c04957e5cbefdb5ce))
* bind audit criteria to installed rubrics ([f39ec42](https://github.com/gurinderu/craft/commit/f39ec422d35256d55a5e0e7750e161f2ea87938c))
* bound matcher subprocess time and output ([9eb8701](https://github.com/gurinderu/craft/commit/9eb8701bed8c86ec08b364e50ae740d2e9e345c2))
* bound rubric reads and avoid unavailable audit retries ([8b331b6](https://github.com/gurinderu/craft/commit/8b331b6a28c958f49aa1e110f6d0975b4820b5c1))
* check-mutation-floor reads the Stryker config values from a marked line, whatever the config prints ([7a30b97](https://github.com/gurinderu/craft/commit/7a30b97727700e55aecd9ff11e50df5bccb8a444))
* check-mutation-floor stops node when the Stryker config keeps it past 60s, and says so ([a0817ad](https://github.com/gurinderu/craft/commit/a0817ad9f1353bf8ec7e75f80a5575830d019356))
* check-skills flags a foreign dependency written as a bare string ([b4f76c4](https://github.com/gurinderu/craft/commit/b4f76c4b0132b1e84a92d3b8db559005c0fce02b))
* **cli:** join a review record named through a symlink to its canonical run ([73bd415](https://github.com/gurinderu/craft/commit/73bd415930090b4466be408929c900a3f40f9cba))
* **cli:** keep pi's own words, not its stream, in a failure the limit check reads ([39d12dc](https://github.com/gurinderu/craft/commit/39d12dc754bc621d849295efdfdb8cafa8d064ca))
* **cli:** stop on a failed pi response and a closed pipe; pin identity wiring and details ([4a252f3](https://github.com/gurinderu/craft/commit/4a252f3e2ecd16dcbb756ebec0bdd63d6bdb6d1d))
* craft init follows a workspace's publish, leaves vendored code out, writes no rule file and cleans the paths it is given ([b6575d9](https://github.com/gurinderu/craft/commit/b6575d913d66c655fde3b7da94d7145475b613fd))
* craft runs retro picks a run's standing part as the report does, and tests the deferred pricing end to end ([4bc7a02](https://github.com/gurinderu/craft/commit/4bc7a0218eb3d0e8a600cb6aaaffe0f358f9120e))
* craft runs retro prices the record a run's part was noted by, not its time, and tests a run whose every part stopped ([ecf9980](https://github.com/gurinderu/craft/commit/ecf9980d7f8d337c6a709c34c4881609a3c27b34))
* craft runs retro, hooks and round-pairs pass a retro mark by ([3c1f438](https://github.com/gurinderu/craft/commit/3c1f438a19dd882c1baa18f0a0af12bd0a4d14d3))
* craft-audit — buy the jobs never tried first, then the least tried, so a job failing each pass starves none ([30ee5ee](https://github.com/gurinderu/craft/commit/30ee5eee2c0a82cc0535d64b290b5158005245fb))
* craft-audit — decide a finding unjudged once, by the severity that routed it and its verifier verdict ([643f4aa](https://github.com/gurinderu/craft/commit/643f4aa642e216c203da14ed04020bc12d4c73da))
* craft-audit — keep the Not filed banner until a refile lands, name a resume on an unfiled record, and list an unjudged finding its harm capped with its lens severity ([4672896](https://github.com/gurinderu/craft/commit/4672896bcc8a5628c4f5395409f64122eab4bd4c))
* craft-audit — list a conflicted path once and never read through a symlinked directory out of the repository ([c2874df](https://github.com/gurinderu/craft/commit/c2874df45d9e651e7afe1a81b9cce3a19515fa6c))
* craft-audit — name the resume command on a record that was not filed ([a7716be](https://github.com/gurinderu/craft/commit/a7716be75100774a6d156836addb226c8a614b36))
* craft-audit — refuse a verifier answer that skips, repeats or misnumbers a finding of its batch ([5f8fe3d](https://github.com/gurinderu/craft/commit/5f8fe3d79e85cfa296f77af0bbb1839f8088f6c4))
* craft-audit — write the run directory before the store write, so a failed write lands no record unkept ([d9b4240](https://github.com/gurinderu/craft/commit/d9b42406d04520db78df40c41540255daffd5d1a))
* craft:retro takes the store's own project key, keeps the person's code out of the draft issue, and hands the write to review-init's step 4 ([e6d63dc](https://github.com/gurinderu/craft/commit/e6d63dc84ae07aced686aff1d742e9dc5001af1a))
* **deps:** override cross-spawn to 7.1.2 in the OpenCode plugin's closure ([7a4df8f](https://github.com/gurinderu/craft/commit/7a4df8f0647352040200da1e3b3122b87462178a))
* **deps:** override cross-spawn to 7.1.2 in the OpenCode plugin's closure ([25d7ad6](https://github.com/gurinderu/craft/commit/25d7ad6105289c7fad1dee907c7069bbfa4dde4c))
* **engine-map:** end spans at generated-only segments, keep excerpts in the root, refuse incomplete inputs ([2f3725c](https://github.com/gurinderu/craft/commit/2f3725c7d45c151f8c0185531c8bb992cbcf57ec))
* **engine-map:** end spans at generated-only segments, keep excerpts in the root, refuse incomplete inputs ([ebd477d](https://github.com/gurinderu/craft/commit/ebd477deba8d7183028f2b71dd084de706d8fb1e))
* **engine-map:** refuse an engine named by a path ([fff3705](https://github.com/gurinderu/craft/commit/fff37056b5d64da09876e67adef81d71764c9902))
* gate-steps holds a script's step to its exact command and refuses masked failures ([f0a8899](https://github.com/gurinderu/craft/commit/f0a8899a49bee92475752c7b47c529cba4dfc1f3))
* gate-steps refuses any gate line or recipe that can hide its failure ([d5ba2a6](https://github.com/gurinderu/craft/commit/d5ba2a695a24c06bd09a51b5c4ad269d5a311648))
* gate-steps requires each xtask repository check as itself, so a recipe and its row cannot drop it together ([16a381b](https://github.com/gurinderu/craft/commit/16a381b51cb0313230a15c7de3fc01a27c00fc6d))
* gate-steps takes the xtask check registry in its own entry, tested as main runs it ([d03851a](https://github.com/gurinderu/craft/commit/d03851afda140e272e9975847191444d453a3991))
* hold the gate's recipes to an allowlist instead of chasing evasions ([f2b369e](https://github.com/gurinderu/craft/commit/f2b369e0adab228ad6bf4561f3ba24b801f9ca5c))
* honor current editor ownership in Rust lens hooks ([80ae9ef](https://github.com/gurinderu/craft/commit/80ae9ef569f9e55c1bbdfb6685f8eb1088c2e2c1))
* honor the option terminator in match-external-findings ([ad3cdb0](https://github.com/gurinderu/craft/commit/ad3cdb04c78599b54d3949919930cf96adede8f7))
* honor triage submit and resume contracts ([114f9ca](https://github.com/gurinderu/craft/commit/114f9ca2017433588880d44372db296987bea84d))
* **hook:** leave the PR author's review comments out, count fixes without merges or the base branch, bound the whole check by one deadline, and fail open on an unreadable run record ([bc69c4b](https://github.com/gurinderu/craft/commit/bc69c4ba66d00dcdd2f22365c5fdc86294ecd6b2))
* **hook:** pass pr-reply's text test only on gh followed by pr or api ([8001686](https://github.com/gurinderu/craft/commit/80016864a02e8896f80a7628624e264450144366))
* **hook:** read $(( as a subshell's command substitution again, not as arithmetic ([1f53a2a](https://github.com/gurinderu/craft/commit/1f53a2a81ad900312a95f03a9074872f749e8986))
* **hook:** read an arithmetic expansion's shift as no here-document ([04c9e8c](https://github.com/gurinderu/craft/commit/04c9e8c45fa0b1104885131dc28fb38586894449))
* **hook:** read gh after a reserved word, and past a wrapper's options and their values ([531e1ba](https://github.com/gurinderu/craft/commit/531e1ba060a56c210f89ad415fd5fb5041d8a44a))
* **hook:** read gh only in command position, past redirections, here-document bodies and comments, and the waiver only in front of it ([5c77ce4](https://github.com/gurinderu/craft/commit/5c77ce4f38a914c99e89ef1055c121ca78fe806f))
* **hook:** remind in another script only on a sign of PR or review work ([64878a4](https://github.com/gurinderu/craft/commit/64878a47dcf832476a20e2a98de3d5e2bb815233))
* **hook:** remind in another script only on a sign of PR or review work, never on time ([48e1536](https://github.com/gurinderu/craft/commit/48e15362432778df150348bcb7f0951638c3d1c1))
* **hook:** say exactly where pr-reply's waiver counts ([29ecb27](https://github.com/gurinderu/craft/commit/29ecb27e5fbf717ae9d580565881664f65196d96))
* **hook:** say that pr-reply's re-review must run on a clean tree ([25c98a7](https://github.com/gurinderu/craft/commit/25c98a704aaa8a157d3d96a2771d8c21ec60b12f))
* **hook:** say that pr-reply's waiver counts in front of gh or of its wrapper ([f907978](https://github.com/gurinderu/craft/commit/f90797888af2c26d4d6ec7adc1c616bb2e2fc4b1))
* **hook:** take a wrapper's next word as an option's value only for the options that take one ([acecc2a](https://github.com/gurinderu/craft/commit/acecc2a7c93530068117aea95aaaaf63a809682b))
* **hook:** take the next word for a cluster of short options whose valued letter is last ([97bb9fd](https://github.com/gurinderu/craft/commit/97bb9fd0e781ebda78ad563d56e9582e5b913487))
* **hook:** test pr-reply's input with two cheap globs again, and say a check it could not make once per session and repo ([ae68b33](https://github.com/gurinderu/craft/commit/ae68b3359275badd039e6a19cb2d2d298e93b4aa))
* keep a round's degraded notes across a stop or a failed submit ([bae5b6f](https://github.com/gurinderu/craft/commit/bae5b6fc6daf7baea469ec7c2e60fae7477e9aaa))
* keep a round's degraded notes across a stop so the resume reports them ([039c88c](https://github.com/gurinderu/craft/commit/039c88ca8adc62cdd288da4b4bafaa84d602b76e))
* keep degraded notes across a failed submit and refuse a fresh start over kept ones ([dde329b](https://github.com/gurinderu/craft/commit/dde329b18f6ee886185927516b979579ea717d8d))
* keep differing OpenCode agent links instead of repointing them ([0e43f5c](https://github.com/gurinderu/craft/commit/0e43f5c42bfe0735177b35df6bd3d18325def5db))
* keep dropped and raced OpenCode lens registrations ([e06450a](https://github.com/gurinderu/craft/commit/e06450a34888d9eaae9c47c4c5a045ec32dd2b33))
* keep every stale OpenCode agent registration for its owner ([69a89c7](https://github.com/gurinderu/craft/commit/69a89c7e970db08a72b27b23d91512124a8c6834))
* keep triage stdin interruptible before starting tasks ([2209dad](https://github.com/gurinderu/craft/commit/2209dadd1296e74cdf3d066725a8553848476ae2))
* lay each package in a fresh stage and replace the previous one whole ([82feb5c](https://github.com/gurinderu/craft/commit/82feb5c60bec1cd7a266d5e6218bd812155aec1e))
* lay refuses a destination that holds a git checkout ([60adfda](https://github.com/gurinderu/craft/commit/60adfdaa615b5e867348690208b5a013b2a793a0))
* lay refuses any destination that holds content ([dd26f29](https://github.com/gurinderu/craft/commit/dd26f29ec3504b19e2acdb7aa0e403e468a5541c))
* lay replaces only an empty directory or an earlier layout of the same host ([35ab602](https://github.com/gurinderu/craft/commit/35ab60264b4e3188aff3efef3917b5c980c4a917))
* let a stop signal end review run's prior decisions read from stdin ([e7f59c5](https://github.com/gurinderu/craft/commit/e7f59c5f6ddb824f5a7530037c1446753ae4a8af))
* let a stop signal end review run's prior decisions read from stdin ([9ea63ee](https://github.com/gurinderu/craft/commit/9ea63ee04ea198609963834476aadfd773bdde13))
* light OpenCode Rust lens agents that never replace an agent registration ([e97b768](https://github.com/gurinderu/craft/commit/e97b7686ce6dde463c24639a2056686ea7d197b5))
* limit Rust lens rubric access to the installed skills tree ([9cacad9](https://github.com/gurinderu/craft/commit/9cacad96c06c6f706c314b112191269ff35bf24c))
* make no ~/.craft/current for a Windows target, where the name craft finds craft.exe ([8883ede](https://github.com/gurinderu/craft/commit/8883ede29a7e4a34e4751c0e972965b13cca7eab))
* **memory:** count two gate tool lenses as one when a record and a finding share the tool rule ([65a934f](https://github.com/gurinderu/craft/commit/65a934f2d845c932d6446e72bdad2a754e9ab21b))
* **memory:** count two gate tool lenses as one when a record and a finding share the tool rule ([841b032](https://github.com/gurinderu/craft/commit/841b0327183aeb72615f5eee19ab0dd49545d777))
* name a recovered start's run in its fallback record ([ad48549](https://github.com/gurinderu/craft/commit/ad48549ec07c86826da037944f033923ee7f47ef))
* name a recovered start's run in its fallback record ([57b89e0](https://github.com/gurinderu/craft/commit/57b89e0cf8f68174cdcba513faa1ca6d090594e8))
* name unreadable engines and test tally ties ([a28d1fa](https://github.com/gurinderu/craft/commit/a28d1fa17fa8cb92ac2255802eefc49c8a11173a))
* never replace an installed OpenCode lens registration ([1aa0e2e](https://github.com/gurinderu/craft/commit/1aa0e2ede1bb35679ab20913011371a2c7e94da6))
* one memory rule for the OpenCode review, by the backend the session recalled from ([4ddb17f](https://github.com/gurinderu/craft/commit/4ddb17f17cc81f46b1742facc1f41bf4633af89f))
* OpenCode tools name the resume as the tool call and check the agents first ([3ec4122](https://github.com/gurinderu/craft/commit/3ec41222d123b918faece610fa20cb4b5c5d9d9a))
* **opencode:** close the Rust lens agents as the review-task agent is ([1028dd2](https://github.com/gurinderu/craft/commit/1028dd2ac080fce0c373546ec95f236878c2f1a0))
* **opencode:** give a refused entry back only where its name is still free, and own a pre-move install's links ([52661f1](https://github.com/gurinderu/craft/commit/52661f1a7c1dcc5768847f35e97380abc8ef09a2))
* **opencode:** hold the 1.x audit report to its record, look up rubrics per check, match the whole review-task prompt, keep foreign install links ([e04f831](https://github.com/gurinderu/craft/commit/e04f8316d7cc19985d563fb87023e8ec0481dc68))
* **opencode:** hold the 1.x audit report to its record, look up rubrics per check, match the whole review-task prompt, keep foreign install links ([c0d91ed](https://github.com/gurinderu/craft/commit/c0d91ed8c657221c075561b5417151aa90c344f4))
* **opencode:** keep final review notices across delivery completion ([1b9415e](https://github.com/gurinderu/craft/commit/1b9415ea28f0c0e27a4953ca6c2aa6b3b816531f))
* **opencode:** keep the review-task agent light — deny its tools and cut the repository's instructions from its requests ([99b15c0](https://github.com/gurinderu/craft/commit/99b15c0f060b9794b2d845d6407b8c6b984254b6))
* **opencode:** keep the review-task agent light on OpenCode 1.x — cut the rule files from its system text and deny craft's three tools by name ([9dfecf8](https://github.com/gurinderu/craft/commit/9dfecf8e8fcff7a5cea37917e9ec884736e7bf97))
* **opencode:** let each light agent read a file outside the project ([59c9e69](https://github.com/gurinderu/craft/commit/59c9e693f6023e1aea5ce01544c42316c11f8f44))
* **opencode:** look for a lens's rubric at the worktree's root too ([210ba8b](https://github.com/gurinderu/craft/commit/210ba8bfde51181b23736501fd4653dc6375c947))
* **opencode:** mark audits with unread rubrics as incomplete ([887b1a8](https://github.com/gurinderu/craft/commit/887b1a818b821bc28f01c1997eb0ef94ff7861f1))
* **opencode:** match the shipped prompt before filtering agent requests ([3df75f9](https://github.com/gurinderu/craft/commit/3df75f9e7b145b7b0ed6f6fa0023551b67b34949))
* **opencode:** name each Rust lens agent's rubric file in the 1.x briefs ([ea88459](https://github.com/gurinderu/craft/commit/ea884590070a7ea6dbe37a82df3b807739e0cef1))
* **opencode:** offer 1.x no subagent for the review's tasks, and stop a child given up while it is created ([71ac044](https://github.com/gurinderu/craft/commit/71ac04454f0971846eaf15c8c2e5afbeb6fd1902))
* **opencode:** own this checkout's pre-move agents, and a previous checkout pulled past the move ([1d073f5](https://github.com/gurinderu/craft/commit/1d073f5f820f0621e87bf9480430a225e8d00dc1))
* **opencode:** read a host error event's message from under its data ([73fdd2f](https://github.com/gurinderu/craft/commit/73fdd2f67b31fb5bf72aa0fe80c12bcb8f22d91d))
* **opencode:** read a host error event's message from under its data ([e2eba2a](https://github.com/gurinderu/craft/commit/e2eba2aad9c8bc4dcdfebca26cb3cbe7cd5ecfe5))
* **opencode:** read global rubrics for direct 1.x lens sessions ([ba4fa68](https://github.com/gurinderu/craft/commit/ba4fa68d454b4a98cf89892f93fc28279e0da69c))
* **opencode:** remove a pre-move install's stale links, never treating the config itself as a checkout ([763d548](https://github.com/gurinderu/craft/commit/763d54864e9c75f6bc97955dcda630d4d68ab1f4))
* **opencode:** resolve audit rules from the installed plugin ([207b0ce](https://github.com/gurinderu/craft/commit/207b0ce1527bfae50e999c61e0b2c7f411f83c92))
* **opencode:** say a pr-reply check it could not make, read only a shell call's input, and dispose every hook when one fails ([c39c007](https://github.com/gurinderu/craft/commit/c39c007f5b7a5aa137b09e3edc805a060533fa0e))
* **opencode:** show v1 review progress and bound child cleanup ([b8dc72a](https://github.com/gurinderu/craft/commit/b8dc72aee6f4b6a0793d806e7c5ab0fea932a031))
* **opencode:** stop empty child replies before retry ([0ec9b20](https://github.com/gurinderu/craft/commit/0ec9b2053a82f6b36e7b7c75dd207a71221712fe))
* **opencode:** test only gh and comment or review in pr-reply's command, as the shell hook does ([b2e346d](https://github.com/gurinderu/craft/commit/b2e346d326882700f6cc37b70f81d80cc255d2ce))
* **opencode:** trust a pre-move plugin link's checkout for craft's names and agents, and the stale pass only for that link ([f4a238e](https://github.com/gurinderu/craft/commit/f4a238ec5ff38d74db7d7bf1596296473711938f))
* **opencode:** trust a pre-move plugin link's directory only when it is a craft checkout ([5a84b15](https://github.com/gurinderu/craft/commit/5a84b15d230039e728f62c8189f1127c3ad94691))
* pin Rust setup in plugin publication jobs ([38fbf9f](https://github.com/gurinderu/craft/commit/38fbf9f51ad8cd7da2ce9b52083df9ece4c30a62))
* preserve engine-map lookup causes and reject coordinate overflow ([5d9cd91](https://github.com/gurinderu/craft/commit/5d9cd9156b282e2005bce793f359a12d9f4165f6))
* preserve matcher diagnostics and JSON indentation parity ([5ae8ab4](https://github.com/gurinderu/craft/commit/5ae8ab42d5e81efb4e22b05ef001fd600a9e77c4))
* preserve OpenCode requests for consumer agent files ([41b4670](https://github.com/gurinderu/craft/commit/41b46704e4d5a87f96d8943ef9cfda29c2506fd8))
* preserve usage-limit cause after lost step recovery ([#540](https://github.com/gurinderu/craft/issues/540)) ([1bcf5b3](https://github.com/gurinderu/craft/commit/1bcf5b3acacab16e8546f3ac2af78a35d9737a85))
* publish immutable lens renders and stage registration switches ([141bc12](https://github.com/gurinderu/craft/commit/141bc12860b96c41d22c9bca04ee76ebaf132f60))
* qualify recovery record claims and strengthen failure tests ([fe87eb1](https://github.com/gurinderu/craft/commit/fe87eb122a373d467a28fa7e4656b2d2bbb331ec))
* recognize exact installer renders in OpenCode lens hooks ([9382c6e](https://github.com/gurinderu/craft/commit/9382c6e325f48576019a5b5ceecff111d2225a8f))
* recover a lost initial review resume through status ([8f9c68e](https://github.com/gurinderu/craft/commit/8f9c68ec670c433e14451edf3d336bf54894f923))
* recover a lost initial review resume through status ([85094fd](https://github.com/gurinderu/craft/commit/85094fd62b4224f0bbd0eea3269fd112ebc2374d))
* recover a resume whose page step the harness refused; name a lost resume's cause as a lost step ([d00051f](https://github.com/gurinderu/craft/commit/d00051f31a3057aff2924c4e14cf0bcad33cfe68))
* recover a start whose first page named its run through status ([e313c12](https://github.com/gurinderu/craft/commit/e313c12518ab60fabd2639ca1c2c44cdd7a71dbd))
* recover a start whose first page named its run through status ([f30544e](https://github.com/gurinderu/craft/commit/f30544ed1c005eb6137c90ec49b5d9afacceaf19))
* reject invalid external review inputs before matching ([78db968](https://github.com/gurinderu/craft/commit/78db968ac16ba54ba48fc2b245b5b799e4afcfd5))
* reject malformed comment pages before matching or caching ([3b63bfa](https://github.com/gurinderu/craft/commit/3b63bfafdbdeb42b8c6176e7c19d6ab4888ecd57))
* reject overflowing VLQ fields and source map coordinates ([295af9c](https://github.com/gurinderu/craft/commit/295af9ce2213a8dda0b09c0e18b0ede7fec8d8ec))
* relink installed OpenCode lenses when replacing a checkout ([1ffdab6](https://github.com/gurinderu/craft/commit/1ffdab61aa1d848114a20174217a191373755a2f))
* render OpenCode lenses in the selected config ([b1daca0](https://github.com/gurinderu/craft/commit/b1daca01eed7327332b8349b9bb75ae1d0d8d4c4))
* report metadata errors while assembling the OpenCode package ([0862b02](https://github.com/gurinderu/craft/commit/0862b02c7a8d91e37c1a195789df1967e87587b8))
* report recovery refusal without guessing run completion ([8912cb9](https://github.com/gurinderu/craft/commit/8912cb9afd3a8d4d25d4692de063ecb731754318))
* report status recovery refusal without guessing run completion ([58a1461](https://github.com/gurinderu/craft/commit/58a1461497130f62487f1ffc781bf0c54276f3e1))
* require an explicit run store when home is unavailable ([9625c7d](https://github.com/gurinderu/craft/commit/9625c7de11b9ed3cf802839b46a6ef058ae1c07d))
* reserve fresh delivery directories outside the checkout ([52017a4](https://github.com/gurinderu/craft/commit/52017a4d56ea34e6c9722f1ac68bb50fa5364c0f))
* reserve package rubric grants for shipped OpenCode lenses ([ef7f0e7](https://github.com/gurinderu/craft/commit/ef7f0e71d49d46560c137eeea07a5a9df388d16f))
* **review:** count a part's lines over the files its slices partition ([3cfca92](https://github.com/gurinderu/craft/commit/3cfca92205552c69521ae0672e64f2a0fe43db5e))
* **review:** cut a part into as many directory slices as its changed lines fill ([60e15ac](https://github.com/gurinderu/craft/commit/60e15ac2305e8f35759461ec1a0529387f8dbf57))
* **review:** read a part's lines for its slicing as its size reads them ([2cb2b92](https://github.com/gurinderu/craft/commit/2cb2b92d532d0d5a74e667ab1f4fb6e37afa7488))
* **review:** refuse --delegate with --prior-decisions from stdin before reading it ([07634ae](https://github.com/gurinderu/craft/commit/07634aefdc001f219393547e0138f47d864f4428))
* **review:** refuse --delegate with --prior-decisions from stdin before reading it ([628d7a1](https://github.com/gurinderu/craft/commit/628d7a15911b2a7ef700c1507a1d1da5d1f6d064))
* **review:** slice a change by its changed lines, not its directories alone ([972c95b](https://github.com/gurinderu/craft/commit/972c95be64f1a62f9f34fb69fa93bd00c7f1cef3))
* **review:** weigh unit batches by the change's one count of lines ([c84fdcc](https://github.com/gurinderu/craft/commit/c84fdcc24fce39a6930710e9b2c08f8cccfedacc))
* **runs:** hold only clean runs to their head, read diff bytes and ignore diff.relative ([0a88cb6](https://github.com/gurinderu/craft/commit/0a88cb64b96f598e60e46b2e5883a7fb5931d74d))
* say a NOT RUN dimension caps an approval, not every verdict ([2bd1559](https://github.com/gurinderu/craft/commit/2bd155953e87e684c48c87b83b2a7df7b44872f9))
* ship the engine-map migration stub in the OpenCode package ([fa982b3](https://github.com/gurinderu/craft/commit/fa982b3d27b53595d9961101cc822f69b4bfba06))
* sort review runs with unparseable timestamps last ([1d9548a](https://github.com/gurinderu/craft/commit/1d9548a3c249996675a2601367dd910a04aea701))
* sort Unicode matcher counts with en-US collation ([cce5340](https://github.com/gurinderu/craft/commit/cce53405b9de7ce089cd94582cef62ff6929447c))
* stop a review at once on a sustained rate-limit refusal ([0e68dea](https://github.com/gurinderu/craft/commit/0e68dea2e776718f07026dd34120db54132b1f2a))
* stop a review at once on a sustained rate-limit refusal ([608bcd4](https://github.com/gurinderu/craft/commit/608bcd4b77e0c112fdbea5fc1447b5e3d0ddee22))
* the audit engine names its plugin root on every submit ([8bb2353](https://github.com/gurinderu/craft/commit/8bb2353df4a9717d4951f672c0729aa099207744))
* the audit gate bounds per-package runs over all unlisted workspaces together ([53574d1](https://github.com/gurinderu/craft/commit/53574d1b85e7409b9c256e5bb687c9bb53bc78c3))
* the audit gate lints every package it takes and stops cleanly ([770db5e](https://github.com/gurinderu/craft/commit/770db5e37ed15c84ea30e554d8e4ff90ef29a768))
* the audit gate reads cargo's member list whatever its separators and banner ([43aee7a](https://github.com/gurinderu/craft/commit/43aee7a69beaafdeb53c2c8bfdc5902e48800114))
* the audit gate takes workspace membership from cargo and says a cut run cannot resume ([4f46076](https://github.com/gurinderu/craft/commit/4f46076bc01532a45bd11e03471aa1634a927525))
* the audit's run ends through the run's single writer ([3a32824](https://github.com/gurinderu/craft/commit/3a328243e30de30a1bc7318181b1ac5141c55748))
* the binary's triage refusals exit as refused arguments; the triage driver reads a stopped status, re-files a lost record, keys a resumed run by its repository ([fe0a7e2](https://github.com/gurinderu/craft/commit/fe0a7e20d8afb70dddad4f670ed539b608c2b1aa))
* the Claude Code drivers keep a round's degraded notes in the run as they arise ([51184ad](https://github.com/gurinderu/craft/commit/51184adb62f014432765d9e87619a53999e80846))
* the engines' step drivers keep a round's degraded notes across a cut ([906be43](https://github.com/gurinderu/craft/commit/906be43dec6f07960a615058bfae442324363249))
* the gate turns red on a base no step takes, and refuses an empty base ([58eb2b7](https://github.com/gurinderu/craft/commit/58eb2b799151208e0b28caac10036d34a845196c))
* the gate's commands, top-level lines and parameters are allowlisted too ([c933606](https://github.com/gurinderu/craft/commit/c93360679b39c7d2ca58e7f9d923cd0c1927f084))
* the mutants of a change still run when a seed tool left the Rust track unknown ([78d9ba4](https://github.com/gurinderu/craft/commit/78d9ba419d2cef51bf0f4a0cefab36aa6e2557b4))
* the OpenCode audit tool says how to pass memory ([9131bd5](https://github.com/gurinderu/craft/commit/9131bd5c6f54b6f5f6394e2e0aebda0227ed5186))
* the OpenCode review names a failed recall instead of hiding it ([bc4b23d](https://github.com/gurinderu/craft/commit/bc4b23d2f3731a455095b886edbca43755d50902))
* the OpenCode review passes the session's recalled records ([3d066f4](https://github.com/gurinderu/craft/commit/3d066f43f54375a8086e5fe492dc3f660427ff04))
* the refused rule-file note trims as the plan does and names the character budget; the properties test sees a refused rule file reach no prompt ([f690179](https://github.com/gurinderu/craft/commit/f690179f048c8e78e56e398796c6d0adaa4979d3))
* the retro offer counts no rust-audit slice nor a release trigger the records cannot carry, keeps its day apart, and no task subprocess takes it ([6e8e331](https://github.com/gurinderu/craft/commit/6e8e3310221f1b27eeda4c78f6af7d3a32f6a0d0))
* the review's resume reads back whole, and the order is tested through the tools ([9f3720c](https://github.com/gurinderu/craft/commit/9f3720c20e6f161783004f9cf3381287a044107c))
* the run-store report's refusals and notes, and tests at its edges ([453dd6e](https://github.com/gurinderu/craft/commit/453dd6ef6c164e2eb49c3e7cb2ccd10ee251b56f))
* the unreachable pinned store is read tolerantly and said once ([7585ffe](https://github.com/gurinderu/craft/commit/7585ffe5358931891863b3598e3be5def8d6f99e))
* treat empty first matches as missing finding IDs ([c60fd7e](https://github.com/gurinderu/craft/commit/c60fd7eda9065abbfe58ef5c714d6e9b4b623df3))
* treat this checkout's review-task under another spelling as current ([88ef047](https://github.com/gurinderu/craft/commit/88ef047fcd40f504772905404c263d8635f7a3cb))
* **triage:** name a lost step beside the stop and the refiling, pin the run hint and refusals in tests ([cb29d9e](https://github.com/gurinderu/craft/commit/cb29d9e96713d0f8975755f59c5fa0c9db5703b3))
* **triage:** name a lost step only when the refile does not answer for it ([2b977b6](https://github.com/gurinderu/craft/commit/2b977b6db73b265242a036074431fd1dbd71a6ae))
* walk the OpenCode import syntax tree without recursion ([153d891](https://github.com/gurinderu/craft/commit/153d89115c4282d1b2010b1fc97bb0d341393eb9))
* write the run's events from one bounded queue with a single writer ([024399a](https://github.com/gurinderu/craft/commit/024399ad765ebb090322baf29d61360f85feecc1))
* write the run's events from one bounded queue with a single writer ([41f220b](https://github.com/gurinderu/craft/commit/41f220b9ef031c3f2f4b987830d3160cae1aa9d6))
* write the version check's case on lines semgrep's bash parser reads ([74417f6](https://github.com/gurinderu/craft/commit/74417f6ae24e516912b34a72227aa0bcab4231d4))
* **xtask:** judge an inline finding by its threads alone, and refetch a PR cached without its head repository ([7e989bd](https://github.com/gurinderu/craft/commit/7e989bd5bb60dde7dceac75b94b2ccd2a5cd0707))
* **xtask:** keep release packages inside the checkout and their refs consistent ([3fd3b8d](https://github.com/gurinderu/craft/commit/3fd3b8d82a870278117b0884e62f9598c7939839))
* **xtask:** keep release packages inside the checkout and their refs consistent ([3983182](https://github.com/gurinderu/craft/commit/39831824980c6a0fbbe36fd0576aef26e526a05a))
* **xtask:** make the external-findings matcher's measurement trustworthy ([fe04be8](https://github.com/gurinderu/craft/commit/fe04be8dc6a18760de31dcece01a5684eedd3550))
* **xtask:** make the external-findings matcher's measurement trustworthy ([b91af58](https://github.com/gurinderu/craft/commit/b91af582f936b514698ee0933ece93bf9192fc78))
* **xtask:** read a plain template import specifier and refuse one the package scan cannot read ([a4b3980](https://github.com/gurinderu/craft/commit/a4b3980d094032ec2057d77e005ac2373a25c034))
* **xtask:** read a plain template import specifier and refuse one the package scan cannot read ([1ab1743](https://github.com/gurinderu/craft/commit/1ab17433aa71d239506709f221df72194330daa4))

## [0.61.0](https://github.com/gurinderu/craft/compare/v0.60.0...v0.61.0) (2026-11-27)


### Features

* cap the lens rounds by an agent budget and a lens by its own round limit ([4e77d55](https://github.com/gurinderu/craft/commit/4e77d5531ac3d4a0d6ac7aee1e0712421c193869))
* compose the review's lenses from the reviewer's profile ([f70b2ca](https://github.com/gurinderu/craft/commit/f70b2ca7475eb41af2397799921034ad7bfe0584))
* compose the review's lenses from the reviewer's profile ([15da54d](https://github.com/gurinderu/craft/commit/15da54d6933551f5fd62f7885daee331b950d1eb))
* craft init proposes the lens composition from the repository's runs ([bc63b63](https://github.com/gurinderu/craft/commit/bc63b636c3b03f320417dc2e6d6c0b30b3b9c8e2))
* craft init proposes the lens composition from the repository's runs and writes it with --lens ([15c8e82](https://github.com/gurinderu/craft/commit/15c8e826508ede05ad91b5998fe0c555d9813f72))
* craft init shows and writes the profile's [mutants] section ([9a4ec3f](https://github.com/gurinderu/craft/commit/9a4ec3f9eed5d84546911592205a161d9bbb1fd2))
* craft init shows the [mutants] section and writes it with --mutants and --mutants-budget ([9cdf552](https://github.com/gurinderu/craft/commit/9cdf552426455ae11af0cc8ea3ab0cbddfc94fad))
* craft triage submit takes the host's limit, a resume and abandoned tasks ([92a59ac](https://github.com/gurinderu/craft/commit/92a59ac26e1ef9983d3bfe407bf14f950165fafc))
* craft triage submit takes the host's limit, a resume and abandoned tasks; a resume files a record that did not land ([c1b60f4](https://github.com/gurinderu/craft/commit/c1b60f4b97844b8ca29acd00acffedb8393a43a7))
* **memory:** anchor a record naming no commit at the merge of the pull request it links ([28eb29c](https://github.com/gurinderu/craft/commit/28eb29ccfdc00b254a9e1ae7296e98c6598846b5))
* **memory:** anchor a record naming no commit at the merge of the pull request it links ([0a02112](https://github.com/gurinderu/craft/commit/0a0211273fd19796b22cb1a2fa4f81b1b6fc295f))
* **memory:** set a finding aside by a record's date when it names no commit ([b383c68](https://github.com/gurinderu/craft/commit/b383c68c98159ac758c0c0571c895e25dc1545d8))
* **memory:** set a finding aside by a record's date when it names no commit ([eef205d](https://github.com/gurinderu/craft/commit/eef205d09c5cfde51de8e394952acc783a9a7156))
* name why a run stopped in its INCOMPLETE record ([095a09f](https://github.com/gurinderu/craft/commit/095a09f103e5bf651fcf82421712e93aa49165b5))
* name why a run stopped in its INCOMPLETE record ([991fb31](https://github.com/gurinderu/craft/commit/991fb31d13d78ee464c67d8f06dc6f3f9c48920c))
* run the change's mutants beside the review's lens rounds ([ac5bdc3](https://github.com/gurinderu/craft/commit/ac5bdc3e0e838e2e3d9e0962fd50fc4fcd4403c2))
* run the change's mutants beside the review's lens rounds ([0ef1c77](https://github.com/gurinderu/craft/commit/0ef1c77d1f58d4db515c9b7fcf11f29c70867ce8))
* the binary counts each part's size from its changed lines; the scout is told it, a runbook's still named by its scout ([cdd7ba0](https://github.com/gurinderu/craft/commit/cdd7ba0a065e5feeb0118526b4950cba1b9f88c8))
* the binary counts the review's size from the changed lines ([80beab0](https://github.com/gurinderu/craft/commit/80beab0ffd86a95460c68e719268276720dacfad))
* the binary files the triage's record in the run store itself ([01da06f](https://github.com/gurinderu/craft/commit/01da06f1fdd8063ee2680840306c4dd205171ff9))
* the binary files the triage's record in the run store itself (start --record) ([7562173](https://github.com/gurinderu/craft/commit/75621736d60525805b6f4dea565a39ff8d53187b))
* **triage:** craft triage start | submit | status ([ed909b8](https://github.com/gurinderu/craft/commit/ed909b891d8cba64ae6d8c2db3526d0b275feed8))
* **triage:** craft triage start | submit | status on the step protocol ([1a5cb0a](https://github.com/gurinderu/craft/commit/1a5cb0add4a79923eb4447fdc6b3b4e4c3e57c75))
* **triage:** render the gatherers', validators' and plan agent's prompts, held to the engine ([2ea859a](https://github.com/gurinderu/craft/commit/2ea859aebcc53697a35d5294b9fe76910d4b1edb))
* **triage:** sift the batch by the review's memory ([5c49994](https://github.com/gurinderu/craft/commit/5c49994c2c16eaaba1bffe0de54fa2d80ccc026d))
* **triage:** sift the batch by the review's memory, held to the engine ([1abb42a](https://github.com/gurinderu/craft/commit/1abb42a723e5dd0c176a63adb867c8a7f15affaa))
* **triage:** start, submit and status on the step protocol, the finished plan and record beside the state ([7a96844](https://github.com/gurinderu/craft/commit/7a968443354055436943381e11fcce868041f9f1))
* **triage:** the run as the binary drives it, derived from its answers and held to the engine ([7c62183](https://github.com/gurinderu/craft/commit/7c6218335179671febb84b81014906c012cf8a62))
* unverified Low and Info findings counted in the report and the answer, listed in unverified.md ([42b4d69](https://github.com/gurinderu/craft/commit/42b4d6937218397e043c6a6dec9b8c48d0569846))
* unverified Low and Info findings counted in the report and the answer, listed in unverified.md beside the report ([2dfd74d](https://github.com/gurinderu/craft/commit/2dfd74dadf41db47117788ddf014a617bc4c4bc9))


### Bug Fixes

* a kept filing is not filed again, the lost record leads every plan, a reused run directory is refused ([6ff90b2](https://github.com/gurinderu/craft/commit/6ff90b2d0f7119b7724e6e3b12d985e838e74991))
* a lens the reviewer's profile turns off leaves every list a critic or gap reads; the run's own word and an empty part keep theirs; --all-lenses refused beside a resume ([5e20a58](https://github.com/gurinderu/craft/commit/5e20a58e270266a58552acda2d095a6fcfa873c3))
* a scout asked for its size must give it; the size rule decided once; two adapted tests keep their guards; the journal knows a scout told its size ([e3fcce8](https://github.com/gurinderu/craft/commit/e3fcce80a940bacdddc2f0772f14454c7794cf14))
* a triage's limit holds its pending tasks alone and lets a complete run finish; the filing is kept once its plan is written ([36d64e6](https://github.com/gurinderu/craft/commit/36d64e6b99ac87bdccfc3eab86d543ee5bb098cf))
* ask the brief status when the harness refuses a status page step ([cd01c90](https://github.com/gurinderu/craft/commit/cd01c90a98efb76a4276008116ff2a0aadb552db))
* both writers order the run record's memory keys as the engines set them ([35ab91e](https://github.com/gurinderu/craft/commit/35ab91e6140b89c9d1dbae08c3b32c4182a36442))
* drop the review agents' own index lines ([88f3682](https://github.com/gurinderu/craft/commit/88f3682cfe98ecda23012a0351ff65ff4c9ecd74))
* findings of the 0.60.0 release review ([b7390e3](https://github.com/gurinderu/craft/commit/b7390e3b12f29e10957f269b212fc11b7cdc98a2))
* hold the off lenses a part never planned even when its planned ones all stay; say when the run's own word beats the profile ([9daa112](https://github.com/gurinderu/craft/commit/9daa112568a0723bcb85f1d0a47ba5e656766681))
* init keeps propose going on an unreadable store, refuses a lens named twice, offers no held state again; the review's record hint names --lens ([b031b4e](https://github.com/gurinderu/craft/commit/b031b4e8edafb969ca273e12b7e1ad02a6b3b6ed))
* init prints only mutants flags a write takes, reports a write as propose does, and refuses a flag of the other mode instead of ignoring it ([6ba4192](https://github.com/gurinderu/craft/commit/6ba41925bd23052bc2e891d9fced434f9660b130))
* leave a failed resume unfiled again and pin each first-command cause ([1d1aad2](https://github.com/gurinderu/craft/commit/1d1aad200148b65def50104bfaca3114e352df57))
* **memory:** base a dated record on the trunk's first parents before its day began anywhere ([7746f95](https://github.com/gurinderu/craft/commit/7746f95a690c17ae167d03501ea6a531e287f301))
* **memory:** check a dated merge-anchored record's scope from its date to the merge, and pin the merge rules' tests ([d89f5fa](https://github.com/gurinderu/craft/commit/d89f5fae29a7b763d40f790efbe873e54e62dc59))
* **memory:** raise a dated merge-anchored record when git cannot list the trunk before its date ([975acd0](https://github.com/gurinderu/craft/commit/975acd0e643bb9f073d9c3e5561c10064c4b4bf2))
* **memory:** raise a merge-anchored record whose scope the trunk changed outside the pull request before its merge, and one whose date the trunk has no commit before ([64cd774](https://github.com/gurinderu/craft/commit/64cd774d9efff18572e23b21f9748a463a3f1f23))
* **memory:** read a merge's parents from its commit object, so a shallow clone's cut-off branch raises a merge-anchored record ([951c0f4](https://github.com/gurinderu/craft/commit/951c0f48eec01151a7a0f037c69a2b08641e0abd))
* **memory:** read a merge's parents from its commit object, so a shallow clone's cut-off branch raises a merge-anchored record ([e1d0303](https://github.com/gurinderu/craft/commit/e1d0303f357eede34d58a5d07ada0483382d5aa2))
* **memory:** resolve a dated record's trunk as the review's default base does ([9edbf20](https://github.com/gurinderu/craft/commit/9edbf204c4d449fedbb283f89a27448e7301ac4f))
* **memory:** run each prior-decision scope-check line from the repository's top level ([6682ed0](https://github.com/gurinderu/craft/commit/6682ed068766d534333d0c0e546035347f654f40))
* **memory:** take a pull request's merge, not a later commit citing it, and name the realm's one pull-request link ([541b4be](https://github.com/gurinderu/craft/commit/541b4beeb2f4f1dfec18afb727d269a5a9044327))
* **memory:** walk a dated record's trunk from its tip and verify origin/HEAD in the scope line ([3f77a3a](https://github.com/gurinderu/craft/commit/3f77a3a37e28a727a3f113a36220ab88bacf0f6b))
* mutants diff from the merge-base, a probe before the tests lens is told, a stop the worker obeys ([d12f9b7](https://github.com/gurinderu/craft/commit/d12f9b79d76dec217ff26d29ce771aee209d4002))
* name a delegated task's failure only by the runtime's own error ([a1b2a28](https://github.com/gurinderu/craft/commit/a1b2a2865b2931b14dfade4ebccdf7583e9b4faf))
* name a tagless way out of a release the guard holds ([4e5dc8e](https://github.com/gurinderu/craft/commit/4e5dc8e7abf30ab2eccdff39e7041c9f54b8c8ea))
* name a tagless way out of a release the guard holds, and read every page of closed PRs for it ([5775a6a](https://github.com/gurinderu/craft/commit/5775a6a158c4967474c859bea6dc8d6db5ac4848))
* name the first command's limit or refusal as a stop's cause ([a15089a](https://github.com/gurinderu/craft/commit/a15089aa9607a89863431ec44caf517dd7c82f0b))
* name the lenses a round not bought leaves out and count only lens dispatches ([58ae710](https://github.com/gurinderu/craft/commit/58ae7102f39abe7cfdc26871275f4b2a8dc97564))
* name what the dead agents said when a whole round dies ([eae7772](https://github.com/gurinderu/craft/commit/eae7772d353cb5a56492f12ab03e2d2b77c19cf3))
* no critic buys back a lens the reviewer's profile turned off; pin the composition's empty and malformed names ([cd22396](https://github.com/gurinderu/craft/commit/cd2239636388c92a495d28154d3bb0772b47afbc))
* read a delegated failure's runtime error in every shape the plugin gives ([8470052](https://github.com/gurinderu/craft/commit/84700524f44fc340df0b1bfe82e1dfb5cb36c8f0))
* review-init says an unreadable store is no finding of no candidates and names the lens refused twice; the yield test sums dead ([17ce23b](https://github.com/gurinderu/craft/commit/17ce23b1b070bca46e05132e83b0e4a0ea7e4d59))
* **review:** a craftRoot check the harness refused says the root was not checked, and what to allow ([07ee61e](https://github.com/gurinderu/craft/commit/07ee61e3bbe7e4d445b1dfc1fb2830038f64be34))
* **review:** a craftRoot check the usage limit stopped says the root was not checked ([aafc131](https://github.com/gurinderu/craft/commit/aafc1311158eb0c122c213f56d948495c8a11f54))
* **review:** a fetch the usage limit stopped says to run again after the reset ([c3f42da](https://github.com/gurinderu/craft/commit/c3f42da639349b69bb10d6b8ddacd6c87bc8bb83))
* **review:** a fetch the usage limit stopped says to run again after the reset, not to pass a local build ([847e69e](https://github.com/gurinderu/craft/commit/847e69e48e1775c7d304b5b54d8508e0ccac69e2))
* **review:** carry a dated or PR-anchored deferral without an adjudicator ([2f40a12](https://github.com/gurinderu/craft/commit/2f40a12cc798fe932b88bce8bdf11fffc634ee63))
* **review:** carry a dated or PR-anchored deferral without an adjudicator ([672582f](https://github.com/gurinderu/craft/commit/672582f26247ce49640bdf81ae64619651bcc029))
* **review:** check a carried deferral by its question's scope ([ab9196c](https://github.com/gurinderu/craft/commit/ab9196c21c1e50cad4522a729e586fd439c93a43))
* **review:** findings of the 0.61.0 release review ([e4c92c8](https://github.com/gurinderu/craft/commit/e4c92c86ea33d09ad82e32780c2817701774b4a7))
* **review:** keep the Rust and Nix intent briefs whole and tighten the compat conditions ([355d03b](https://github.com/gurinderu/craft/commit/355d03bf8b892a7d531b7a1ca7394ec33230396f))
* **review:** make the general lens briefs language- and domain-neutral ([7323cc5](https://github.com/gurinderu/craft/commit/7323cc50da33b1626d6b32d7a75a689999d25876))
* **review:** make the general lens briefs language- and domain-neutral ([ceeefa9](https://github.com/gurinderu/craft/commit/ceeefa9ddf50087ce30f46a63b1b041013771755))
* **review:** read a manifest-only change's no-mutant exit as an answer, and show a short mutants run under Degraded ([0b9a17a](https://github.com/gurinderu/craft/commit/0b9a17a290570b62d4a31ea1854a27aabf495c79))
* **review:** refuse a lens composition with a typed error ([69319fc](https://github.com/gurinderu/craft/commit/69319fc7a1cf3d20dbdd7b6083e66247d16e8a25))
* **review:** say a mutants run that fell short as degraded, and that the review runs the tests ([7b919ea](https://github.com/gurinderu/craft/commit/7b919ea18033001fe9a69294997d7ee6f3b059bd))
* **review:** say a mutants worker that never answered may have left cargo-mutants running, and where ([3741793](https://github.com/gurinderu/craft/commit/37417937bd26424f33e6d6984c359a725aa647b0))
* **review:** say no reviewed paths ranked the cut when none were given; parity checks the note both ways ([bc57300](https://github.com/gurinderu/craft/commit/bc57300a359b793e7b77838e79a739a34b23dde8))
* **review:** tell a stop on the usage limit once ([c630899](https://github.com/gurinderu/craft/commit/c630899c3fd95a284b46b78651267f3a69805811))
* **review:** tell a stop on the usage limit once, not "review stopped: stopped:" ([fa05b8a](https://github.com/gurinderu/craft/commit/fa05b8ad47722aae672671debf379ec45bf2d07b))
* **review:** the craftRoot check's stop line names the check, not a fetch or a local build ([aafe8b3](https://github.com/gurinderu/craft/commit/aafe8b3e0fbc6c3a2d3cc4e99cf70956028bf33f))
* **review:** word the lost-telemetry section as the engine does — one space per line-break run, cut at 300 UTF-16 units ([658501b](https://github.com/gurinderu/craft/commit/658501ba94101fd6b0b5705ea413a4b792e874d8))
* rust-audit and the hosts' review summary keep the count of held findings; test the finished answer, the stale file and Info; findings list in its own module ([767e663](https://github.com/gurinderu/craft/commit/767e663845a2486d7d1812c7e43676082b5fc7dc))
* spend the agent budget on every lens dispatch and base it on the resendable ([abb42ba](https://github.com/gurinderu/craft/commit/abb42ba3e921d379dd7210ff9f56de828a9e9843))
* take a failed exit's stdout only for opencode's error events ([4de53a3](https://github.com/gurinderu/craft/commit/4de53a355287805037a108250b80811176924e15))
* tell a failed exit's error events from its stream by what the backend read ([1f3b4ab](https://github.com/gurinderu/craft/commit/1f3b4aba7653536b241af9d68f9bd6a7a2bac0c3))
* tell the binary only what a dead agent itself wrote ([f917ba4](https://github.com/gurinderu/craft/commit/f917ba4249f4f68779500b51cdb1183754d611da))
* the mutants probe obeys the start's stop and the dev shell's nix; pin the nested workspace and the diff's paths ([1ee77d8](https://github.com/gurinderu/craft/commit/1ee77d834336bf5e5ad1a209da051bd04023b4e2))
* **triage:** a failed note save fails only while a pending task's file stays; the note's cause pinned ([7882a7d](https://github.com/gurinderu/craft/commit/7882a7d792aff47b49589e8253cd1aeadf2c76f8))
* **triage:** degraded notes lead the plan, a finished run's files in its status, refusals before any agent, memory prompts and models held ([d4e58ad](https://github.com/gurinderu/craft/commit/d4e58ad62013558b77217113db5ae6d6b150bf64))
* **triage:** the unmoved-file note says what its next read does, a done run's note never fails its step; DEGRADED in the summary ([1d55095](https://github.com/gurinderu/craft/commit/1d5509501662d4ac76c2f9283cb008ec91b176e5))

## [0.60.0](https://github.com/gurinderu/craft/compare/v0.59.0...v0.60.0) (2026-11-24)


### Features

* cut what each lens re-reads and read a large step in pages ([cf000d6](https://github.com/gurinderu/craft/commit/cf000d69d693f83ccd2e481b0a78180306585ddd))
* run OpenCode 2.x review tasks as child sessions of the calling session ([e7bbb1c](https://github.com/gurinderu/craft/commit/e7bbb1c6b9a90873eb370a7a5d2613a05131b5b1))
* spend review tokens only where a lens yields ([ce4c2d2](https://github.com/gurinderu/craft/commit/ce4c2d298394765deccceefdb77e2f6a1f873b23))


### Bug Fixes

* a lens dispatch that dies in any round is a hole ([eb237c4](https://github.com/gurinderu/craft/commit/eb237c4be0065bcbedec732569a54a86c74b3174))
* drop the cross-round retry, read a sliced part's data in one security dispatch ([3456a9f](https://github.com/gurinderu/craft/commit/3456a9f92373031c22bbd47aa463dbab6e2917dc))
* drop the over-wide money words and join the branch signal end to end ([08421a9](https://github.com/gurinderu/craft/commit/08421a9f4e983d97030e8d48a3f382029d1c1455))
* hold the paged step file's refusals to every host's own error text and name why a page step was not read ([3e96f2b](https://github.com/gurinderu/craft/commit/3e96f2bbb1fdcc73ca572430b3971a3382b95ae0))
* keep a refused page read's publication unknown and refuse a FIFO or a second link on every host ([50a1590](https://github.com/gurinderu/craft/commit/50a1590b1d4037055fe9731026eaf41f3c6dac49))
* read a step's page only from its own run and treat any failed page as unread ([ee3eea4](https://github.com/gurinderu/craft/commit/ee3eea448e41c8c39158df87fd81d9929a39fec6))
* widen the lens-gating signals so the low-yield lenses are not silently dropped ([6249e30](https://github.com/gurinderu/craft/commit/6249e30041082e3018f55dd939c8742aff211832))

## [0.59.0](https://github.com/gurinderu/craft/compare/v0.58.0...v0.59.0) (2026-11-24)


### Features

* post a chosen finding and read PR rejections from the binary ([153b1a6](https://github.com/gurinderu/craft/commit/153b1a692d69ef149fb6099d1f6df06ca9674476))
* review a Markdown runbook as a procedure, and rate a test that passes on a broken implementation at least Medium ([6437416](https://github.com/gurinderu/craft/commit/643741653188314db87a76efb905aa892f8a56ac))
* run cargo-mutants on a change's diff ([51ae32d](https://github.com/gurinderu/craft/commit/51ae32d8b1dcdf3ce8bfd5b54b36a0c70b593bdf))
* triage's content and pure logic in the Rust CLI ([6a9b50b](https://github.com/gurinderu/craft/commit/6a9b50b10d285ad9d47c81b2096794c923fcb73c))


### Bug Fixes

* a closed-PR retry names a fetch it could not make and passes over a PR it could not read ([be7ce9f](https://github.com/gurinderu/craft/commit/be7ce9f6b37fd4a5c949d41ced40482309feb604))
* a doubtful finding's retry trusts the PR its record names ([92d24df](https://github.com/gurinderu/craft/commit/92d24df88674e8869d239aba04a6df961ff3975e))
* a fork PR's author no longer settles a craft finding as a human decision ([5a224eb](https://github.com/gurinderu/craft/commit/5a224ebfbb9ad5744e5f9bec673ae30cb6954a8f))
* a post mark keeps array-shaped choices, and a retry wedged on a closed PR says how out ([a7148cb](https://github.com/gurinderu/craft/commit/a7148cb375ee598506a9047a4005e0346b6234ff))
* a PR the record recorded is read for the comment before its head is judged ([18036e3](https://github.com/gurinderu/craft/commit/18036e3b00faa49f493514f8bade6f05aa3943c1))
* a retry of craft review post names its PR; no closed PR is searched ([3ba553b](https://github.com/gurinderu/craft/commit/3ba553bd43a201c9d0cae9d0462c835cdc0333aa))
* ask each lens to read its rubric whole and say which files it read ([0ddb6bc](https://github.com/gurinderu/craft/commit/0ddb6bcebf2b48ebedb6f1354343e65bcfabc640))
* ask the graph for callers before the metrics and read its answer by column ([4b603e8](https://github.com/gurinderu/craft/commit/4b603e83066750c56d127d9421d6e2228a9ad310))
* build every coverage gap through one writer that its rankers undo ([3b4b3e7](https://github.com/gurinderu/craft/commit/3b4b3e7e8712bc02865ead9bda6b995a6566d2a8))
* carry a lost set-aside note to the person and keep its file counted ([c981691](https://github.com/gurinderu/craft/commit/c9816911415a27b876c48d0891f9d5cfa24091b9))
* close a here-document only on its exact delimiter, and open none on an arithmetic shift ([faef31a](https://github.com/gurinderu/craft/commit/faef31a91220ad38fd35af8f12de82dd52fbf05f))
* close the 0.59.0 release review's findings ([f393f5a](https://github.com/gurinderu/craft/commit/f393f5af075a20136054f5856dea81a70ad939cb))
* count a refused answer once when its set-aside is cut off ([fef3877](https://github.com/gurinderu/craft/commit/fef3877e88dd3360dc427d009e76ecd183d38d8d))
* count only a stop still in its grace and settle inline when no thread is free ([e8ff857](https://github.com/gurinderu/craft/commit/e8ff857a93ed5776d05179061762adb181ed692a))
* craft review post reads the review's own dirty flag and finds a retry's comment on a closed PR ([d55a508](https://github.com/gurinderu/craft/commit/d55a508014d71b6f7a383100ff1756c35611d20a))
* craft review post remembers the PR before posting, and a retry takes it ([e97311a](https://github.com/gurinderu/craft/commit/e97311ae45c56bde9669533eaea1352616e664d5))
* craft-triage keeps the engine's key order and its parity compares JSON text ([04ca12a](https://github.com/gurinderu/craft/commit/04ca12ac69815feae57baa78d729fce1ce66a284))
* decide once whether the complexity lens could look ([6d85f6b](https://github.com/gurinderu/craft/commit/6d85f6b124cb207e13af276a313f61497a62183c))
* defer a refused stop's grace to the settle and pin craft's exit on a real group ([3fc2b2f](https://github.com/gurinderu/craft/commit/3fc2b2f48e7a8b79e9b7a313cd2dae75762e1f12))
* diff paths relative to the cargo workspace for cargo mutants --in-diff ([01de329](https://github.com/gurinderu/craft/commit/01de3297ac3f6e5bd4f8b17a04bdbeb81d8b9302))
* drop a redundant guard in the verified-harm raise and pin that a harm short of must-fix raises nothing ([0881e88](https://github.com/gurinderu/craft/commit/0881e88f0dcd0af791e78f6eb9f922b267194864))
* fail a task whose refused file never moves aside ([402489f](https://github.com/gurinderu/craft/commit/402489f3ac94fec5bba0944a3e175379a99efdb1))
* fail the submit when its set-aside notes cannot be saved ([a00ed3a](https://github.com/gurinderu/craft/commit/a00ed3a4872413dbd62193f1ec7b489bba585cb9))
* feed the complexity lens the graph's numbers and run every lens on the lean task agent ([c7d5b20](https://github.com/gurinderu/craft/commit/c7d5b20fc396e316f50f20dab9450165bd6ceb1c))
* feed the complexity lens the graph's numbers the binary reads itself ([b55585e](https://github.com/gurinderu/craft/commit/b55585e4064482065faa98fa76b79190b9306519))
* file coverage gaps in their own capped field, apart from notRun ([18de3bb](https://github.com/gurinderu/craft/commit/18de3bbb45176abab0447edf4f493f1c2533df3b))
* guard craft review post against forks, closed PRs, dirty reviews and lost retries ([e1fbbc6](https://github.com/gurinderu/craft/commit/e1fbbc6dfc0d6a697d09827d39756fcf2659e792))
* hand on an unreadable launcher note cleaned and count a degraded audit recall once ([f17fc31](https://github.com/gurinderu/craft/commit/f17fc3117d6ba90c63bd13a6f5d03109cc63a88c))
* hand the critic's complexity lens the metrics schema, and name what a measured lens left unmeasured ([d3bbdb4](https://github.com/gurinderu/craft/commit/d3bbdb495b9d1cdfc95ae8e0606f1aab6d797505))
* hand the runbook lens a renamed runbook at both its paths ([27480ae](https://github.com/gurinderu/craft/commit/27480ae3d17c1ff7ff6a6f95f67445a5b4558183))
* hold an unreadable runbook as a coverage gap, and read heredoc bodies and multi-line quotes as their command ([02649f2](https://github.com/gurinderu/craft/commit/02649f225bd9e0751961fb00805eecc87e1288f3))
* keep a floor of the graph's budget for the metrics and name what they could not read ([d9d72b6](https://github.com/gurinderu/craft/commit/d9d72b62d0d7c8545e7d900d847e8241d51f437e))
* keep a nothing-to-review run held by an unread runbook a full review for the pre-PR check ([5596c33](https://github.com/gurinderu/craft/commit/5596c334aafa45a05b1ab809e06337324918170e))
* keep outputTokens indicative and count a run's cost by enrich-cost ([90ffe08](https://github.com/gurinderu/craft/commit/90ffe08dd3118ed2c072b517d44de073d44afe9b))
* keep the large-record memory tests off allocator fragmentation ([e78d29e](https://github.com/gurinderu/craft/commit/e78d29eadd679766e9d7fec93088c4d1d555a550)), closes [#474](https://github.com/gurinderu/craft/issues/474)
* know a re-filed record that landed by its first filing's proof ([3292435](https://github.com/gurinderu/craft/commit/3292435602ba5df86446996809dfffb5743b7cf0))
* lead a recall whose answer was only truncated as partly read, not not read ([34b1cf7](https://github.com/gurinderu/craft/commit/34b1cf759b9743c9908dea9503902f95e59d158a))
* lead an empty recall whose answer was truncated as not read again ([4ebf7b0](https://github.com/gurinderu/craft/commit/4ebf7b0f5efef6e943129bbb3e6c5f2032e8782c))
* leave a newer craft's run untouched by `review comment` too, and pin every guard ([f343827](https://github.com/gurinderu/craft/commit/f343827e70426b23b48e42182adb6c21dc6a147b))
* leave a newer craft's run untouched, and test the earlier format's re-files honestly ([6ca15d0](https://github.com/gurinderu/craft/commit/6ca15d06cd7f6effd1b3834f9ff91395693cbab2))
* mark records whose outputTokens is the run's turn delta instead of guessing by version ([1e143ab](https://github.com/gurinderu/craft/commit/1e143ab6741bfb7cf2ff629bd923c09738b22659))
* match a renamed runbook under its old path and read every option's value ([3624c5f](https://github.com/gurinderu/craft/commit/3624c5fa6b2d76fbf7dadf9ff921dfa0d8096ccc))
* name a dead recall agent apart, refuse a blank or space-separated degraded note and count every degraded recall ([798bb91](https://github.com/gurinderu/craft/commit/798bb911a4548694747bc7d315aa0c24336dafb0))
* name a partly failed, dead or truncated recall as degraded and hand it to every nested review ([17b9801](https://github.com/gurinderu/craft/commit/17b98012af7569f932fa27f59ef271f7ec977240))
* name a run whose plugin root is unknown once, not again as lenses that read no rubric ([33e827d](https://github.com/gurinderu/craft/commit/33e827d97972db65cd8d9027c638e2a453e72dff))
* name every capped coverage gap and treat a dead critic metrics lens as one ([a28a3de](https://github.com/gurinderu/craft/commit/a28a3de6c831aac73e3a97532685aece5652ba9a))
* name the skills no path was found for once, whatever phase the run ends in ([ab6504d](https://github.com/gurinderu/craft/commit/ab6504d719db585d9f9f7f9cc1d60076e6694d3d))
* name what a critic-admitted complexity lens left unmeasured, and test its sift through the phase ([495f530](https://github.com/gurinderu/craft/commit/495f5301cf62a2fca362dbd612448a81e147ce4f))
* never slice the runbook lens, and count a renamed runbook once ([1ee2c22](https://github.com/gurinderu/craft/commit/1ee2c22b1e7d6135c86ec4f90b638269a0639a3c))
* on a state-format refusal file again only what the run kept or lost, and send a newer run back ([f05eb5a](https://github.com/gurinderu/craft/commit/f05eb5af34eaf57ed4fd769ae432ba25e169c540))
* one unmeasured note for the plan's and the critic's metrics lenses, pinned to their parts ([a77ea63](https://github.com/gurinderu/craft/commit/a77ea63c79c078acfa192552d2e6ae531083ac65))
* open a here-document after an unquoted let, count shell arithmetic parentheses one by one, and drive class-settled pinning through the triage engine ([cf30b18](https://github.com/gurinderu/craft/commit/cf30b18c1ab2185d0c43ee7b406d87eab1053175))
* page an MCP recall, keep the text fallback and carry a failed recall to every engine ([0dc24ee](https://github.com/gurinderu/craft/commit/0dc24ee937d3b9c98f2ee360ec0cc82596a28f92))
* pin finish's exit wiring and spare the grace thread a refused spawn ([5885cb3](https://github.com/gurinderu/craft/commit/5885cb3dc55fef40ef9d13dcbb742d897e342b86))
* pin only the class-1 verdicts the noise class itself turned ([1b94a82](https://github.com/gurinderu/craft/commit/1b94a826316893c2f77455d79cd9d8e53fd71d29))
* pin the extra lenses' exit reason for a held nothing-to-review run, and a lone parenthesis in shell arithmetic ([ff014fd](https://github.com/gurinderu/craft/commit/ff014fdc0798191bae12164a8353fecd2fe671bb))
* point the Doubtful line and the review workflow's whenToUse at `craft review post` ([f4d5ed6](https://github.com/gurinderu/craft/commit/f4d5ed6a84ce672853ff18356fc32db8a43e4227))
* post a detached-HEAD run's finding on the PR it reviewed ([397407f](https://github.com/gurinderu/craft/commit/397407f6b4a5b74911f81c519711b39bd9b8c5c2))
* post a doubtful finding only on its own branch's PR ([e317aa7](https://github.com/gurinderu/craft/commit/e317aa7bd69552353c128c6c490161f75693bd18))
* post only on a same-repo PR of the record's branch that holds its commit ([5f32dc2](https://github.com/gurinderu/craft/commit/5f32dc283672c849f31b5d06f70a8c136994a0a9))
* probe the graph before reading an empty answer as nothing to judge ([e125e41](https://github.com/gurinderu/craft/commit/e125e4103512026ef05ea96488fe2d9554b7feab))
* raise a Low weak assertion to Medium when its verifier confirms the unmet test promise ([03e91d1](https://github.com/gurinderu/craft/commit/03e91d10b6a5cea6fce94a6b2bb8adb16a25821b))
* rank a coverage gap by its lens and kind, not its per-run text ([47648fe](https://github.com/gurinderu/craft/commit/47648fe8f68817bd592f5efcbbd3becd9d77c162))
* rank coverage gaps as fragility beside notRun in retro and run analysis ([c5e0c27](https://github.com/gurinderu/craft/commit/c5e0c27a3de3bdeaa6d128f59333c58fe0d37273))
* read a run's diff.dirty whatever its state format, and pin the named own-PR route ([3f7dc22](https://github.com/gurinderu/craft/commit/3f7dc2226e980d94d1d498b416b03acddd7c924f))
* read JavaScript's whitespace, trim, String() and Number() through craft_store::js everywhere ([9e5f66b](https://github.com/gurinderu/craft/commit/9e5f66be3cd4f407ad0c594303003184a41e5a66))
* read runbooks with pulldown-cmark on both sides of the diff ([2cf08cb](https://github.com/gurinderu/craft/commit/2cf08cb558f7616553af3d515c71a44b497353f9))
* read the test-promise floor only to a weak assertion still at Low ([cdf9dd1](https://github.com/gurinderu/craft/commit/cdf9dd168da9a7286ac88313bb8aeef12a1a865a))
* read zero diff-selected mutants as a path check, and sharpen the mutants evals ([0f9aeb9](https://github.com/gurinderu/craft/commit/0f9aeb91d686b5d964bb2bdcb935e144d6f73921))
* recall craft records from an MCP graph by their attribute and name an empty recall that failed ([649d5e5](https://github.com/gurinderu/craft/commit/649d5e5bd2cb0a06639abc52bc476615e82ddfa1))
* recall craft records from an MCP store by attribute, page it whole and name a degraded recall everywhere ([72a9c1c](https://github.com/gurinderu/craft/commit/72a9c1cf6d60bd451b12dfd76f4cacdb0952c598))
* record a run's own output tokens and mark them as the turn's indicative delta ([1496932](https://github.com/gurinderu/craft/commit/1496932ef24ed0cecf21b10c28ac1256055d919f))
* record a run's own output tokens, not the session's ([53363b1](https://github.com/gurinderu/craft/commit/53363b123156cd8a96bbef02a3e99034736bea01))
* refuse a pre-0.59 run by the state format, filing its records first ([abf1179](https://github.com/gurinderu/craft/commit/abf1179b4eaf8f048185211db6f845739c24ba20))
* refuse an older state format's run, file its kept records once, leave a newer craft's run alone ([ed86ae4](https://github.com/gurinderu/craft/commit/ed86ae483365684e6a8bd92c55d9b9ec84c6985b))
* refuse to resume a run an earlier binary started whose plan runs a metrics lens ([b623e2d](https://github.com/gurinderu/craft/commit/b623e2d1923ebc5053c496af1a3cd7cad309a3d2))
* restore class-settled verdicts rewritten in place, name the weak-assertion exception wherever a light pass is described, and carry shell arithmetic across a continuation ([d7458b3](https://github.com/gurinderu/craft/commit/d7458b36da92771e577a2522b6a2115c7feb0e96))
* restore the verdicts a noise class settled when the triage plan drops them ([420611a](https://github.com/gurinderu/craft/commit/420611ace93a01ec3ae49f1f87c8132c9457a9ce))
* return a finished step when only its set-aside note is lost ([2029680](https://github.com/gurinderu/craft/commit/202968073d789acbe8f160f87821dcb9ed1c2ef8))
* route a Low weak assertion to its verifier, light pass included, so a confirmed unmet promise can raise it ([99c1e78](https://github.com/gurinderu/craft/commit/99c1e782985cca6c5b654371f4cb342f5061e9c0))
* run a refused stop's grace in the drop instead of deferring it ([94d4d46](https://github.com/gurinderu/craft/commit/94d4d46f9886b96db47beacbbd06a4140d33c99f))
* run the memory recall's text search beside the attribute listings and merge by id ([f89ce10](https://github.com/gurinderu/craft/commit/f89ce101800291c339f574096ba840ea38e9ce9a))
* run the Rust and Nix lenses on the lean task agent ([2fd6af0](https://github.com/gurinderu/craft/commit/2fd6af0e37fb8a7dafee5cf623b24c64b2b2ba82))
* settle stopped agent groups before craft exits and pin the exit wiring ([d80f3f1](https://github.com/gurinderu/craft/commit/d80f3f11d3b967a40839abcf3fea3c0b956b60fd))
* take a runbook only when its change touches a step, and read it safely ([e200225](https://github.com/gurinderu/craft/commit/e200225d622e9e85f7d71da184a2fe743ae65e0f))
* take a shell line as a step when a known command appears anywhere on it ([ff7f667](https://github.com/gurinderu/craft/commit/ff7f667077acd55cfe945c2aab8f421edf39ed89))
* type the doubtful-post mark's errors so a refusal is told from an I/O failure ([241f325](https://github.com/gurinderu/craft/commit/241f325a78810313959464e8cc0844baadb50b7f))

## [0.58.0](https://github.com/gurinderu/craft/compare/v0.57.0...v0.58.0) (2026-11-22)


### Features

* deliver native init through legacy adapters and POSIX entry ([8a45ac5](https://github.com/gurinderu/craft/commit/8a45ac585574828a2a503a2edb00b47781afba8f))
* discover init integrations without system Node ([434d7fe](https://github.com/gurinderu/craft/commit/434d7fecb55e3815bc4e5bea405e4068328de865))
* drop the legacy Node entries and let craft init read named manifests ([d6d8296](https://github.com/gurinderu/craft/commit/d6d82964c5a73b2d87d0fc8e7527663af8c40f11))
* remove the Node entries `integrations/shared/recurring-findings.mjs` and `integrations/shared/craft-externals.mjs`: run `craft runs recurring` and `craft init` instead ([d6d8296](https://github.com/gurinderu/craft/commit/d6d82964c5a73b2d87d0fc8e7527663af8c40f11))
* fold cost, sorting choice and develop cycle into run records from the binary ([31edb4b](https://github.com/gurinderu/craft/commit/31edb4bab4de2cb0f0a2cb309cf4013a2a38ca0f))
* get the craft binary through sh, not Node, in skills and the review engine ([d15a0be](https://github.com/gurinderu/craft/commit/d15a0be04cdb02349e676ad02ab940431d1985ed))
* record each lens round's unique yield after dedup ([1fba601](https://github.com/gurinderu/craft/commit/1fba601b645f603dcaa8970db497a708b8ad5f5e))
* resolve structural-search paths by module, imports and crate ([271907d](https://github.com/gurinderu/craft/commit/271907dd29d920c45148ae50676128f892b389b7))
* run craft init natively without system Node ([1f7e247](https://github.com/gurinderu/craft/commit/1f7e247e08985b6b1c7061ca327959521e37d1c4))
* run the review engine's untyped tasks on a lean task agent ([04170fa](https://github.com/gurinderu/craft/commit/04170fa2cf9828dcbe3e3f0842b608d71fda3c2a))


### Bug Fixes

* attribute round yield only to lens rounds and split it by severity and origin ([216858c](https://github.com/gurinderu/craft/commit/216858c32c49fb192ba5a2f2752543020e6179c1))
* bound native origin stdout by the git deadline ([d9a4e7f](https://github.com/gurinderu/craft/commit/d9a4e7f81eff4f09b129213e97bfc8b3aaf66f6d))
* check the dev shell's clippy matches its rustc and print the exact nix command ([924f022](https://github.com/gurinderu/craft/commit/924f0221b555a5810a4a4e129bbff9aadadbfbb6))
* **cli:** write a symlinked MEMORY.md through its link ([3b2ecd7](https://github.com/gurinderu/craft/commit/3b2ecd729893289589831abb41e9c4cd031150ee))
* count a High a human set aside as not open in develop ([54e8e42](https://github.com/gurinderu/craft/commit/54e8e4222763f01a53dd8ae5e51c057374f2bebb))
* count only active records as missing from the index and narrow the no-write marker ([8a70729](https://github.com/gurinderu/craft/commit/8a70729b58d9ea3ef8282d7b44831369061b30b1))
* fetch and cache craft.exe under Git Bash, MSYS and Cygwin on Windows ([c925bc6](https://github.com/gurinderu/craft/commit/c925bc613e9b4208493dfd25b5dad305dd981adc))
* fold a resumed run before the version slice and sum each workflow's cost once ([f57e57a](https://github.com/gurinderu/craft/commit/f57e57aae7ee868b8120304359876b8dfba8a1ef))
* fold a stopped run's fallback record into its resumed run ([35ba31b](https://github.com/gurinderu/craft/commit/35ba31b495e3b4a20cb874c2f16c8411a1a40d79))
* give craft's memory its own index and rank what the memory bounds keep ([8ea2213](https://github.com/gurinderu/craft/commit/8ea2213fb808ea0efb42b0dc68484d45bdafb73f))
* give craft's memory its own index under harness memory ([91c633f](https://github.com/gurinderu/craft/commit/91c633f0571d335834f9a8f8ed8652c223739231))
* honour a no-write marker after a heading or note prefix ([39a61ca](https://github.com/gurinderu/craft/commit/39a61ca5b5e5a144a27ca551bb55c42753324ff4))
* **init:** interrupt a versionMatch past its time and memory budget ([e75c4e9](https://github.com/gurinderu/craft/commit/e75c4e99fd518fdb50c64a3d46a7c5f37d76f45e))
* judge a human-decided High within the bound and bound a record's pattern ([fdbe336](https://github.com/gurinderu/craft/commit/fdbe3361ec8e71ecaf9f770e9a0ff8c40eaac3c6))
* keep a legacy record's id as written so two ranges stay two records ([09f9d13](https://github.com/gurinderu/craft/commit/09f9d138c2acee8aa7e0e6367317e9d12b0c1a61))
* keep project rules setting Highs aside as before ([a7b3a62](https://github.com/gurinderu/craft/commit/a7b3a626b52f6d801fdcfff126777f1da08bb964))
* keep the addressing-findings skill under its line bound ([83b6947](https://github.com/gurinderu/craft/commit/83b6947956b3b71288bbdb0f03b1311e63a1f8f4))
* keep the pattern budget to a record's versionMatch and let a manifest fail alone ([81b5377](https://github.com/gurinderu/craft/commit/81b5377592648c2e230e955de54c3e531e474ea5))
* keep the prior-decisions note outside the quoted refused command ([54a802e](https://github.com/gurinderu/craft/commit/54a802e5f4cda466d912c3d5c6c1b8276fe435ed))
* keep the repo's own reviewers out of light re-review rounds ([f965073](https://github.com/gurinderu/craft/commit/f965073c47962d7511ee276fc91143b9d78ab75c))
* let a human's decision set a High aside while its code is unchanged ([8a2c1d1](https://github.com/gurinderu/craft/commit/8a2c1d13bf5dce264821e808f05e838d01eb6226))
* let a project rule strike the findings and plan items it covers ([313b707](https://github.com/gurinderu/craft/commit/313b7072f8da1353f75b65ae66201b6c2ed02097))
* let a review agent find its rubric without the root variable and say when it can't ([e6f714f](https://github.com/gurinderu/craft/commit/e6f714fed77623d7dcf862fc52bb4a5836c8ae7f))
* let craft init read named manifests past the walk bound ([2d7af92](https://github.com/gurinderu/craft/commit/2d7af92c4a43cd48d1143e49a70a20af240ca3cf))
* log the lean task agent's fallback as a cost, not a degraded run ([c6252ab](https://github.com/gurinderu/craft/commit/c6252abe3d60fd1ab14e353ba581cd146f74627f))
* mark a run's cost partial when a part was not measured, and fold stopped-only runs before the slice ([784ed9f](https://github.com/gurinderu/craft/commit/784ed9f463ddda7c922550f70e4a6b9a0e676576))
* match skill names without building a regexp ([1a91410](https://github.com/gurinderu/craft/commit/1a914109282a8f9293f991c77f99933d0cf68250))
* **memory:** group pairs past the judges' bound by the rank-aware test ([eca50d0](https://github.com/gurinderu/craft/commit/eca50d05ef0d3379f612e70ba536436a521ce1b5))
* **memory:** rank capped records by the audit's changed files and say so ([4cb969f](https://github.com/gurinderu/craft/commit/4cb969ff9fff04f6ebad66a460c0664198971411))
* name every rubric by its path in the task prompt ([f0f5931](https://github.com/gurinderu/craft/commit/f0f5931e5f66d80f0d84e8527c53d5f11670cc5b))
* name the refused command and how to allow it when a service step is denied ([24a1066](https://github.com/gurinderu/craft/commit/24a10661749f9b8b450f25cc99b461a4748fe95a))
* never write harness memory on a recall and find records the index missed ([2b88083](https://github.com/gurinderu/craft/commit/2b88083b19f26400b71b9f731b2a51e7de6212be))
* point the review agents at their rubric files ([771042f](https://github.com/gurinderu/craft/commit/771042fff2eb5c0bbe021e9770d2cd25754708c7))
* rank what the memory bounds keep instead of cutting at random ([3dd3cb5](https://github.com/gurinderu/craft/commit/3dd3cb57006fd6b6aaa37fabb4143ab6f2f5a821))
* re-cost a record by run directory again and refuse an amend without touching any record ([c69a48b](https://github.com/gurinderu/craft/commit/c69a48b905c0e74ca417eca9703df14e9351ff94))
* re-review rounds of develop run light ([d8c216a](https://github.com/gurinderu/craft/commit/d8c216a5e1c15eb3cd290bc453a82e3c54aeb00b))
* read a memory scope that carries a line range and refuse writing one ([dee93f0](https://github.com/gurinderu/craft/commit/dee93f0954df73a69738722a14cbd6c9642fabb3))
* recall every project rule whatever its scope in the skill and the prompt ([379357b](https://github.com/gurinderu/craft/commit/379357b8d6fd53b7b9708c2dc46db3496fd10bb9))
* report an unreadable run store instead of treating it as missing ([60f4414](https://github.com/gurinderu/craft/commit/60f44145cb5a2c226fe567af69335574931c8597)), closes [#450](https://github.com/gurinderu/craft/issues/450)
* route code-graph tasks to an agent with the graph tools on every host ([7ad05d5](https://github.com/gurinderu/craft/commit/7ad05d520f1c0c2fb301ea9257c8b64029d881f7))
* run the Rust gate inside the checkout's Nix dev shell when it has one ([ef659e4](https://github.com/gurinderu/craft/commit/ef659e42a23a9145a26af9d2604271327c64ff14))
* say an unreadable store's error once and tell the skills to report it ([d26e316](https://github.com/gurinderu/craft/commit/d26e316dfeccfe47487d92dd83a2634928ffad30))
* tell a human's decision by an explicit field ([d1f7153](https://github.com/gurinderu/craft/commit/d1f7153eb63a93912f092d1a193bb1f6d4a22db9))
* tell the dev shell's clippy from the host's by sysroot and read E0514 as unknown ([7a961e7](https://github.com/gurinderu/craft/commit/7a961e758adf7fee0a83f580061efa3e5aa69006))
* walk past a plugin copy of another version and pin the fetch's environment ([a9f6037](https://github.com/gurinderu/craft/commit/a9f60375c9e2275ff9555d2207f6cdf999ca755b))
* word the memory bounds' notes by what ranked them and normalise recalled paths ([3b5a8c8](https://github.com/gurinderu/craft/commit/3b5a8c86babb47536f97df244f6d4a27269b65df))


### Performance Improvements

* match a manifest's lines in batches through one engine script ([8e15b6e](https://github.com/gurinderu/craft/commit/8e15b6e68408e72d07cf9f2cd29a421afabad65f))

## [0.57.0](https://github.com/gurinderu/craft/compare/v0.56.0...v0.57.0) (2026-11-21)


### Features

* add a design lens that judges the decisions a change makes ([a9a4b99](https://github.com/gurinderu/craft/commit/a9a4b99d62192e4c6a4e9081b810a896a17a5f42))
* **consumers:** search a too-common name by path through its owner ([6a134f8](https://github.com/gurinderu/craft/commit/6a134f85f39b20f7caa86262705da038103af79e))
* find calls of too-common names through their owner's path, with tree-sitter in the binary ([3f2a572](https://github.com/gurinderu/craft/commit/3f2a572969187b34bda235f84c2f34635cd2c897))
* language profiles extend the general lenses ([2befcee](https://github.com/gurinderu/craft/commit/2befceed314ad2278f73cb20002799e2c3e2abf3))
* move recurring findings reader into the Rust CLI ([b818e6f](https://github.com/gurinderu/craft/commit/b818e6fdf1f4a20343f82543e58ff391c1ad1852))
* the security floor adds only the profile's security lenses ([2a65786](https://github.com/gurinderu/craft/commit/2a65786c4dea1ee69c4d62df5f29380ed75d7e12))


### Bug Fixes

* a retained filing conflict no longer blocks writes to other records ([7c0edad](https://github.com/gurinderu/craft/commit/7c0edad3f1aba537835093718cbc3b8019ad14d2))
* compare mutation head globs without legacy aliases ([e2f989f](https://github.com/gurinderu/craft/commit/e2f989ff4a0418051ab534d07d9e33ab42aa573e))
* **consumers:** keep the structural search to paths that can reach the item ([784ef3b](https://github.com/gurinderu/craft/commit/784ef3b06a91defecd236192b0cf78b28f18252a))
* fence writer admission by native process identity ([bbab5ea](https://github.com/gurinderu/craft/commit/bbab5ea1c0f696ee96eeafd92355f8ec48db752d))
* give documented invariants an owner and keep the critic off a missing index ([f4e824e](https://github.com/gurinderu/craft/commit/f4e824e02b69febc1f054f7f293eb3040f32320d))
* keep the recurring malformed-UTF-8 test off the temporary path ([d7e8f50](https://github.com/gurinderu/craft/commit/d7e8f5006528c957cba1e66a2a48f1a0ac7e94a0))
* make run-store filing recoverable and preserve UTF-16 ([846e26c](https://github.com/gurinderu/craft/commit/846e26ce26c614346ad7104b0e16c69463f41608))
* make the helper deadline test independent of machine load ([ae4f019](https://github.com/gurinderu/craft/commit/ae4f019f622c4f6f280c7fbe31bd4ec1c979125b))
* name a filing-conflict remedy that keeps the run record ([a5ec83e](https://github.com/gurinderu/craft/commit/a5ec83ebf9860132b16bff5be30bf65dc25caa69))
* narrow the design signal and seed each profile's design lens with its own ([b3c6ca4](https://github.com/gurinderu/craft/commit/b3c6ca44d52e32ab058d4cc5f673b028aa15c37b))
* preserve mutation coverage ratchet after relocation ([493ceba](https://github.com/gurinderu/craft/commit/493cebaf6025811e8d38b815df02c45d9bc9a371))
* preserve recurrence adapter download credentials ([4bb882a](https://github.com/gurinderu/craft/commit/4bb882a395c406e2d060b33bfbbb92885eda090a))
* read production code from the profile's own files and only &lt;name&gt;.spec.&lt;ext&gt; as a test ([682a01c](https://github.com/gurinderu/craft/commit/682a01cafc1fc2e6afb10f3a5e15ac1cc9c18cb6))
* remind a stale or plain non-Latin request, per dispatch variant ([cdff6c1](https://github.com/gurinderu/craft/commit/cdff6c1c07108afb80be119ebc259c3693a7443b))
* say craft's hook lines once, not on every message or reviewer launch ([02338d7](https://github.com/gurinderu/craft/commit/02338d79ff8df554da0afaa9de77146bc7e1ec04))
* stop the hooks repeating their reminder and dispatch lines ([514b485](https://github.com/gurinderu/craft/commit/514b48524123d4799142e665a8eafe526597c94a))
* time the reminder from any craft text, background covers foreground ([b3b7421](https://github.com/gurinderu/craft/commit/b3b742100ab6c360168e44cfbae1399aaa70283e))

### Code Refactoring

* move every JavaScript module under `integrations/`: shared modules from `lib/` to `integrations/shared/`, the authored engines from `src/` to `integrations/claude-code/src/` — a path written down by hand outside craft (such as `<plugin>/lib/craft-log-run.mjs enrich-cost`) now reads `<plugin>/integrations/shared/craft-log-run.mjs` ([8f3be14](https://github.com/gurinderu/craft/commit/8f3be14f))

## [0.56.0](https://github.com/gurinderu/craft/compare/v0.55.0...v0.56.0) (2026-11-21)


### Features

* index and ask the code graph for the consumers list, under the review's own lock ([a0c3a22](https://github.com/gurinderu/craft/commit/a0c3a22293b9482afdb62c535452a19de8f6c299))
* move a finding past its file's end to its symbol's line ([7f8a0c2](https://github.com/gurinderu/craft/commit/7f8a0c29d95357b549830d95085c0ee4eb514806))
* offer review profile setup in OpenCode ([5f64644](https://github.com/gurinderu/craft/commit/5f646441235941455a63ae92212d2980df08f048))
* review .sql files with a SQL profile and its migrations and queries lenses ([7c981b5](https://github.com/gurinderu/craft/commit/7c981b5515d804e6530e4d3aba5b73dbe5036690))
* run the plugin hooks as the craft binary, fetched in the background ([ed46c11](https://github.com/gurinderu/craft/commit/ed46c11f7434d1bcdd6f2bc703e00352cd12c2c9))
* run the Rust performance lens on every review and catch needless allocation ([6c3b445](https://github.com/gurinderu/craft/commit/6c3b44581aa97cde6055f5a5bd09d1cc0f78c3b2))
* write and inspect run store in the CLI ([58109cd](https://github.com/gurinderu/craft/commit/58109cd9abb9ac75147f8e99f3b68678e397d794))


### Bug Fixes

* a checkpoint field two slices disagreed about stays poisoned ([fb590ff](https://github.com/gurinderu/craft/commit/fb590ffc3d030c81a2759f06f16e162dde429579))
* ask a code graph no profile records, and free a hung index's lock ([98dce96](https://github.com/gurinderu/craft/commit/98dce963b837b245bd9136c64202bbd60feeeb82))
* keep the caller's GIT_SSH or core.sshCommand in craft's remote git ([f9f487c](https://github.com/gurinderu/craft/commit/f9f487c42b9d92b385fc3be8a7694335c00d0882))
* lay the PR worktree as craft's remote git runs, detached and prompt-free ([aac6188](https://github.com/gurinderu/craft/commit/aac618882a392ebddcf8ad4ed9084fc96e0762ef))
* one home for run dirs and the store, git read once per filing, index bytes kept by both writers ([d2593f8](https://github.com/gurinderu/craft/commit/d2593f8b5ba681ddc5a77f4ed98e2b30fce9e292))
* only the binary indexes the code graph, under one lock with a heartbeat ([147a6b5](https://github.com/gurinderu/craft/commit/147a6b5d7e3656b8242e2a77044787ca60900019))
* pin a model on every agent the triage and audit engines spawn ([b5285bf](https://github.com/gurinderu/craft/commit/b5285bf149687b7a64b42e4daff511ad66ac2fd1))
* rate every PER rule by the harm it names and scope the pub exclusion to released items ([9749c56](https://github.com/gurinderu/craft/commit/9749c569f43d0eaaec304c4186edd78dfb61acfa))
* read a partial clone's objects without a lazy fetch and name the missing ones ([1bc0ec6](https://github.com/gurinderu/craft/commit/1bc0ec64a639d2aae16dc8fe4127611c136e4add))
* stop a group gently, so a stopped git leaves no lock in the user's repository ([16ad70c](https://github.com/gurinderu/craft/commit/16ad70c79e82fb713ced43b7ae7487cd10cd54e1)), closes [#419](https://github.com/gurinderu/craft/issues/419)

## [0.55.0](https://github.com/gurinderu/craft/compare/v0.54.1...v0.55.0) (2026-11-20)


### Features

* check an opened PR for a full craft review of its head over its base, asking GitHub for both, and warn when there is none or say why it could not check ([5b88626](https://github.com/gurinderu/craft/commit/5b8862613cb2a47a3442f3bd7cb1fcea3c9643f2))
* hand every lens a consumers list of the symbols a change touches ([84881a4](https://github.com/gurinderu/craft/commit/84881a42fd0e1613bff2a7a2430a176e00a413de))
* make develop's final full review always a fresh craft:review over the branch diff ([dca59eb](https://github.com/gurinderu/craft/commit/dca59ebeb8ff214d6409d8bbea3f642686aeac46))
* run a declared reviewer beside develop's final full craft:review, never instead of it ([c0207d9](https://github.com/gurinderu/craft/commit/c0207d9d10aca93d459391b1f1fa1ffc3f721d42))
* say in the SessionStart hook that a repo's roles run beside the final full craft:review, never replace it ([8c01ca1](https://github.com/gurinderu/craft/commit/8c01ca1b7bd40509add2e0db9f9d15042a2c15fc))


### Bug Fixes

* ask for a fresh review after a stop during a review run's start ([db89979](https://github.com/gurinderu/craft/commit/db899795a26c652d8507da73f41d8acf30790d78))
* close open issues — flaky test, fixtures, step split, prompt stop in start, loud unread changed lines ([90fc705](https://github.com/gurinderu/craft/commit/90fc7055d0b76da43e3cc8f65ed7ef6c60955461))
* count a nothing-to-review full review and read a bare trunk base against origin in the opened-PR check ([38170e0](https://github.com/gurinderu/craft/commit/38170e0861b71fc5cec7d0c70f1162d853f54477))
* drop a CRLF line's carriage return in the streamed name search ([3821a3b](https://github.com/gurinderu/craft/commit/3821a3b5d4aff27bbac238d828dc3d681386f714))
* file a finished review round once, even when its step is too large to relay ([e664736](https://github.com/gurinderu/craft/commit/e664736307acd599783fe8ed1f250a38aae13641))
* grade a weak test assertion by the regression it lets through, judge its reach on that regression, hold every weak assertion to should-fix, and keep harm 'text' for text alone ([6eb993a](https://github.com/gurinderu/craft/commit/6eb993a5244a8f9902360066883ab3f64a3aefde))
* hand a confined lens only its units' consumers, the seam pass every line, and no other profile the Rust list ([c3a6c4e](https://github.com/gurinderu/craft/commit/c3a6c4e6a7d6349d9be1107b0d0a29195e3b4c0c))
* hand the lenses every consumers gap they can act on, from one list of the gap fields ([5d45244](https://github.com/gurinderu/craft/commit/5d45244bdcc089b1ac7b9237bb51d97416eb1c83))
* hold a critic-admitted lens to the CONSUMERS lines its prompt shows ([0bcca60](https://github.com/gurinderu/craft/commit/0bcca60747390dad69a687637854112f9c8d5702))
* judge the CONSUMERS lines left to the seam pass by their own track's seam pass ([06bc73a](https://github.com/gurinderu/craft/commit/06bc73ab77c6982ccd9871393b6c76e30dad107b))
* keep a briefly read run's degraded, stop and worktree lines, and brief any unreadable status ([05dde00](https://github.com/gurinderu/craft/commit/05dde00f07392e8ff1e35e3caca4f12f31a23c90))
* keep the CONSUMERS lines a stopped lens round's answers left unmarked ([bc99b83](https://github.com/gurinderu/craft/commit/bc99b836633a79c85c073fae985a37f6bb3a943f))
* keep the review going on a changed path that is not UTF-8, listing the change as git quotes it ([21236dd](https://github.com/gurinderu/craft/commit/21236dd0e8e7b1ec3e2df3245f772a5c9e6e8647))
* kill a source git's whole process group on a stop or timeout ([e406458](https://github.com/gurinderu/craft/commit/e4064589512c7f66a089f40816284f01fb4adf94))
* let the binary find its own installed plugin copy to file the run record ([84e4907](https://github.com/gurinderu/craft/commit/84e4907fdd24b9cc123122a56db4ae194cb1a044))
* list every consumer the change reaches, and say what the list misses ([14fd3df](https://github.com/gurinderu/craft/commit/14fd3df0ee0269143ff5f769b51df9ce0d90e0f1))
* name CONSUMERS lines no lens or seam pass actually read ([091af3f](https://github.com/gurinderu/craft/commit/091af3f7d8fc89add7f0662272e502593117d284))
* name craft's full review host-neutrally in the SessionStart hook's first line ([c542135](https://github.com/gurinderu/craft/commit/c54213521bdc8107cbfa9e8544d3a12d3cbddf59))
* name every changed symbol the consumers list leaves out, keep a name per file, read only regular files and leave test items out ([ec1210b](https://github.com/gurinderu/craft/commit/ec1210b9d28553e4c79070d68a6fe6d5d99f0e03))
* name the CONSUMERS lines only the seam pass read ([b9ab64b](https://github.com/gurinderu/craft/commit/b9ab64bd22571ec897c9fa8d91fd1f6b54e259a8))
* print a finished step without the chain's ledger, so a re-review round is filed once ([add8254](https://github.com/gurinderu/craft/commit/add82544f77170cdec688cec350da30c6ae74e63))
* rank Critical above must-fix and set Pre-existing aside in the external findings match ([3c826de](https://github.com/gurinderu/craft/commit/3c826dee643cb1eab06d96092b85818409ed05be))
* read a changed path holding a space, a quote or a non-ASCII byte as its own name ([5c2c72e](https://github.com/gurinderu/craft/commit/5c2c72ed9a25e21780e29c546f5636c9bbefeb98))
* read a finished run's end from a bounded brief status, so no size files an INCOMPLETE twin ([64be583](https://github.com/gurinderu/craft/commit/64be583b025205d89f7bdd22899cb4164c0b08d4))
* read fluence-review's current format in the external-findings matcher ([a2d5df6](https://github.com/gurinderu/craft/commit/a2d5df66756a2420281ce677f43f8696f0f2dd0c))
* read the sources' git output from a private, unlinked, bounded spool, run the opened-PR hook's base fetch detached, and kill the whole process group on every early exit ([ae2709e](https://github.com/gurinderu/craft/commit/ae2709e1e072774e732e3ccd7f00e50a4e45e5c2)), closes [#417](https://github.com/gurinderu/craft/issues/417)
* refuse --delta when the round reaches back to the branch point or past it, judged on the round's own base before any task ([d207e5a](https://github.com/gurinderu/craft/commit/d207e5a4f6f8ff61995a57c896e88f8e1f5f92d5))
* run every git and gate tool the binary starts in a session of its own with no terminal, so none asks on it: craft's own git with no credential prompt and ssh's askpass off unless the caller set a rule, the caller's own askpass kept, and a remote git failure named with a credential hint ([953c751](https://github.com/gurinderu/craft/commit/953c751bdd0d97aee15bdd3512aa4a41bfb3b692)), closes [#417](https://github.com/gurinderu/craft/issues/417)
* say an unfiled run record aloud and find the plugin root from the installed copy ([47f09ee](https://github.com/gurinderu/craft/commit/47f09eeb5dd21cccf48a896385ad7e9d8a3fc58c))
* say an unfiled run record among the run's degraded notes, in its report and verdict ([1ac107a](https://github.com/gurinderu/craft/commit/1ac107a7292a2bf58f4755d813e97f8f1bc75972))
* say nothing about the opened-PR check's binary unless the Bash call opened a PR ([b2e7b13](https://github.com/gurinderu/craft/commit/b2e7b1371355821dd235465278e2027cb9f1a645))
* say when the gate or the publication could not read the change's lines ([1009f06](https://github.com/gurinderu/craft/commit/1009f066d7d9637167a79836883507004504dca3)), closes [#414](https://github.com/gurinderu/craft/issues/414)
* say why no consumers list was built, name the item a pure deletion changes, read the diff from the recorded merge-base and start the list before the gate ([d9c1707](https://github.com/gurinderu/craft/commit/d9c1707efe811a2c74c78f164a018ad6f6153888))
* search a name in Rust sources only, streamed and bounded in lines and time ([6f694bc](https://github.com/gurinderu/craft/commit/6f694bcc029ec69a146d010384c7bd0dcf7308ab))
* stop a review run's start promptly on a stopping signal ([f6aabe5](https://github.com/gurinderu/craft/commit/f6aabe549a36e8bbfb0e97eff8c5ee083c020859)), closes [#411](https://github.com/gurinderu/craft/issues/411)
* take a lens answer that leaves CONSUMERS lines unmarked at once and report the lines ([21236dd](https://github.com/gurinderu/craft/commit/21236dd0e8e7b1ec3e2df3245f772a5c9e6e8647))
* write the fluence marker regex without a literal '&lt;!--' so semgrep parses the file ([e927867](https://github.com/gurinderu/craft/commit/e92786756322544719419d29d172490190280677))


### Performance Improvements

* find a file's test modules once, not once per changed line ([c487d0b](https://github.com/gurinderu/craft/commit/c487d0b8da4d3830eefc8b6fda01d05610804e9e))

## [0.54.1](https://github.com/gurinderu/craft/compare/v0.54.0...v0.54.1) (2026-11-15)


### Bug Fixes

* craft init names a reusable workflow's job as GitHub reports it ([e93d785](https://github.com/gurinderu/craft/commit/e93d7850fae4409ebe93ddec634adf202bc21b4b))
* map a reusable workflow's jobs by the check GitHub reports them under ([193af39](https://github.com/gurinderu/craft/commit/193af390cc282a6ce3acc6e3c31afe05cccdd761))
* name a job reached through a chain of calls by the whole chain ([1b0d26c](https://github.com/gurinderu/craft/commit/1b0d26ccc63a26a4b16779eebbca26026c393baa))
* propose a called job once when callers of one name report it ([cb92597](https://github.com/gurinderu/craft/commit/cb92597845bb0c763cecb7149fc76d51777389a6))

## [0.54.0](https://github.com/gurinderu/craft/compare/v0.53.0...v0.54.0) (2026-11-13)


### Features

* a delta or light round never approves ([729da4d](https://github.com/gurinderu/craft/commit/729da4d7d61ffe150eae55cfe10165132ae9dbe2))
* a re-review of fix commits says it is a delta and never approves ([db9f5a4](https://github.com/gurinderu/craft/commit/db9f5a49e9271c51358f9314534b8dd46448988c))
* failure-window and reconciler lenses read retries, recreated objects and the loop's driver ([ac9b4f2](https://github.com/gurinderu/craft/commit/ac9b4f23aef0ff1436429c05e708fdb183819005))
* verify failure-path Lows, never approve a delta or light round, sharper failure and reconciler lenses ([da2afb1](https://github.com/gurinderu/craft/commit/da2afb152816dcd926bf1567c610c84f74b05448))
* verify Low findings on failure paths ([7877308](https://github.com/gurinderu/craft/commit/78773082a49679e13aefd0f6814eb172bb13fe19))


### Bug Fixes

* a review request in any language runs craft, and the review never approves on GitHub ([f1b62b7](https://github.com/gurinderu/craft/commit/f1b62b723e2bc16da60da6596729072eaabe45fc))
* a review request in any language runs craft, and the review never approves on GitHub ([53ad472](https://github.com/gurinderu/craft/commit/53ad4721d8bb9f9d9be7bda7146f94197b4e7b96))
* a stop in the critic's pass keeps the first pass's findings ([fa529d5](https://github.com/gurinderu/craft/commit/fa529d56cba9254942b89cd3870ef45ce82eb7a9))
* a stop mid-round reports the answers that round already holds ([8af4815](https://github.com/gurinderu/craft/commit/8af48151fac9a6a8d024820935557a6f22b91b1e))
* a stopped run's note names the phase the stop cut short ([e859d19](https://github.com/gurinderu/craft/commit/e859d19013040d2e32135e4f490cb176e6ebff3b))
* a stopped run's report keeps its findings ([4e77958](https://github.com/gurinderu/craft/commit/4e77958865f67691b1f2a89284bfa39d18640c1a))
* a stopped run's report keeps its findings ([0fd15b9](https://github.com/gurinderu/craft/commit/0fd15b9a891f54cc51700301a3c93ee963a74fd1))
* review findings on the failure-path and reduced-round changes ([82fee26](https://github.com/gurinderu/craft/commit/82fee2608135bf9fe52fa96413ce1eaf9e2c973c))
* the worktree note names the Claude Code engine only for its runs ([de270d0](https://github.com/gurinderu/craft/commit/de270d0c6eb678847e3f065e56ad202805fcee0c))

## [0.53.0](https://github.com/gurinderu/craft/compare/v0.52.0...v0.53.0) (2026-11-13)


### Features

* craft lays its own worktree for a PR review whose head the checkout lacks ([b63914f](https://github.com/gurinderu/craft/commit/b63914f2b50d2a439d687426326aa1f6448b7e7a))
* craft lays its own worktree for a PR review whose head the checkout lacks ([f633720](https://github.com/gurinderu/craft/commit/f6337202c3918a5f2b6a9db645b2fe02c2774e07))
* one worktree per PR head, never moved ([a93775f](https://github.com/gurinderu/craft/commit/a93775ff157d1544ede2e00fe0b0f84c9bd8e2da))
* the pi backend sets the thinking level by task tier ([5f7c51c](https://github.com/gurinderu/craft/commit/5f7c51c624a604a1a871daffb6c2936fcafd822f))
* the pi backend sets the thinking level by task tier ([6c290a1](https://github.com/gurinderu/craft/commit/6c290a1f805fbce9f3f53b9da5ae34641326bed6))
* worktree review checks OpenCode there, lays one at a time ([3902415](https://github.com/gurinderu/craft/commit/3902415afd54a93b2690e0ede5d3d404f69ad763))


### Bug Fixes

* a pr= run's fallback record is keyed to craft's worktree it reviewed ([167a3fa](https://github.com/gurinderu/craft/commit/167a3facbb8bae5191084384192ee776d822b11d))
* carry the host's thinking levels into the worktree's host tests ([7df963b](https://github.com/gurinderu/craft/commit/7df963b4d616194488c47f74b6de59c14f787606))
* name the thinking level's source and the pi surface ([5f1cc21](https://github.com/gurinderu/craft/commit/5f1cc2173e49d60d34bb7e832693df12ce52b4d4))
* release 0.53.0 review — the gate writes nothing in craft's PR worktree, the PR's host config named ([1407713](https://github.com/gurinderu/craft/commit/1407713308ae41b3c3582794760fae728fa73c82))
* review run compares the step's repo with its checkout resolved ([e3f00c2](https://github.com/gurinderu/craft/commit/e3f00c2007eedbd3845107f2068b8ad56c3eb370))
* the gate writes no tracked file in craft's own PR worktree ([36441f6](https://github.com/gurinderu/craft/commit/36441f604dfd88fe8b0fb68ab8cde63b1fae35e1))
* the worktree line says how the engine's task agents read craft's PR worktree ([cc39ec2](https://github.com/gurinderu/craft/commit/cc39ec27057f064af627ab6b174c29dc60c9471c))

## [0.52.0](https://github.com/gurinderu/craft/compare/v0.51.0...v0.52.0) (2026-11-12)


### ⚠ BREAKING CHANGES

* the OpenCode command /review is now /craft-review.

### Features

* install craft on OpenCode 2.x with one opencode plugin add ([8c667c3](https://github.com/gurinderu/craft/commit/8c667c31b75fd2ec276ad22f7cb21eff7469b2fd))
* show the review's progress in the OpenCode 2.x TUI footer ([c4158cd](https://github.com/gurinderu/craft/commit/c4158cd611399f185df4735083c96687dc4b9436))
* show the review's progress in the OpenCode 2.x TUI footer ([4ea3811](https://github.com/gurinderu/craft/commit/4ea3811a1cd56177d319eae6cc95b320d37de204))


### Bug Fixes

* carry a CLI review's host through its checkpoints and recovery ([e81b6ba](https://github.com/gurinderu/craft/commit/e81b6ba0a97a283622492f43d3f4d518220c4dd3))
* fail a review agent that could not look instead of counting it clean ([ef25f8b](https://github.com/gurinderu/craft/commit/ef25f8b069956d1faab277498061779b99442032))
* fail a review agent that could not look instead of counting it clean ([af8a9ef](https://github.com/gurinderu/craft/commit/af8a9ef9c9606064a701a0736b63f43a73aa33d7))
* list the shrinkwrap in the OpenCode package's files, so the installer keeps it ([ca42c92](https://github.com/gurinderu/craft/commit/ca42c921f3a1afdfeebf4ba2a2cafda01cf990f6))
* name the Codex review command by its path and warn at start when Codex cannot run it ([31a57f4](https://github.com/gurinderu/craft/commit/31a57f402519836b77214ed9f97a1b2f97638ba5))
* name the real host in a CLI review's run record ([1d3fc3d](https://github.com/gurinderu/craft/commit/1d3fc3d966e7877d9239114579995c26919d63e2))
* name the review command by its bin/craft path in the Codex and pi skills ([608dcbc](https://github.com/gurinderu/craft/commit/608dcbcb54de38f9199086407474de42286fd6d4))
* read an agent's could-not-look as a literal true, before its schema ([01ac7c1](https://github.com/gurinderu/craft/commit/01ac7c1539fdbf9573461beb66f9924a5b22a930))
* say Codex readiness lines only on a sandbox-setup failure, honour the role-hook switches and log them as said ([c620c5c](https://github.com/gurinderu/craft/commit/c620c5cbb9f7c1a1b576d4472ff8343773d8b277))
* ship the OpenCode 2.x package with no npm dependencies ([d1fce01](https://github.com/gurinderu/craft/commit/d1fce0190ce3e57e6a88f86c085d2bd92dbfba3a))
* ship what the craft binary and the skills need in the OpenCode package, and its lockfile ([8cb6f9b](https://github.com/gurinderu/craft/commit/8cb6f9b2f7b5e9bc0a9c68622930d2c96497ebe6))
* warn a Codex session at start when its sandbox or the craft binary will block the review ([cb58ac9](https://github.com/gurinderu/craft/commit/cb58ac9952cb005bc8096cd2616e40f1e5e3ee4e))

## [0.51.0](https://github.com/gurinderu/craft/compare/v0.50.1...v0.51.0) (2026-11-12)


### Features

* **cli:** run the opencode backend on 1.x ([498a103](https://github.com/gurinderu/craft/commit/498a103bcf1116e5a1e893e528d76fb0b14570f8))
* **review:** craft review run drives Codex, pi and OpenCode reviews from the binary ([9855636](https://github.com/gurinderu/craft/commit/9855636184189099c1b2aca763d91ef2d920f40d))


### Bug Fixes

* **cli:** a stopped craft review run stops its tasks and files the run INCOMPLETE ([fd19fff](https://github.com/gurinderu/craft/commit/fd19fff6a886304f2ef8e7efdf259477c98e9417))
* **cli:** on opencode 1.x never name a subagent when the agent list is unreadable ([522f114](https://github.com/gurinderu/craft/commit/522f11435dbd551a0e71e28a4ff115a76a9670c4))
* fail closed when the strict-type-checked preset entry is missing ([490fad3](https://github.com/gurinderu/craft/commit/490fad30af460bcf4b3ea5e47f4cc691bc59e3c1))
* give Codex an upgrade path and pin the pi install to the release tag ([e51acae](https://github.com/gurinderu/craft/commit/e51acae80299642fb855e461356e4ae26bbfc7a6))
* keep prettier off the manifests release-please rewrites ([2571053](https://github.com/gurinderu/craft/commit/25710533e5b8f525d3f0b3d2590a71207cb0dfe8))
* match the pre-commit lint filter to the lint scope ([c4f7ee9](https://github.com/gurinderu/craft/commit/c4f7ee9104156a8942bd3ae24b053477ff0f4a91))
* name the preset lookup a knip production entry ([0510895](https://github.com/gurinderu/craft/commit/0510895947e76c80725be1e2247dd11d407a8085))
* **opencode:** CRAFT_OPENCODE_MODELS takes effect through the review tool ([da8ec6b](https://github.com/gurinderu/craft/commit/da8ec6b01693dcde0f8e2a03f7dd1ce8990ac81a))
* pin the Codex and OpenCode installs to the release tag ([09e2259](https://github.com/gurinderu/craft/commit/09e225974703f94779277872c5c8d105be4ec410))
* pin the host installs to the release tag ([48c9b71](https://github.com/gurinderu/craft/commit/48c9b717378144032ec306af4de28823f26ed348))
* re-anchor two nosemgrep suppressions the reformat moved ([3a05327](https://github.com/gurinderu/craft/commit/3a05327a4867ad5f7dece3d2a266b948cffeaf6f))
* run each pre-commit check only when its files are staged ([083be85](https://github.com/gurinderu/craft/commit/083be85b0d2d21783b98995d96defe60423d5cc4))

## [0.50.1](https://github.com/gurinderu/craft/compare/v0.50.0...v0.50.1) (2026-11-11)


### ⚠ Behaviour changes on upgrade

* **OpenCode 2.x:** craft's `review`, `rust-audit` and `triage-findings` now refuse up front with an INCOMPLETE answer that names the tool, and open no session. Their child sessions did not answer on OpenCode 2.2.7, and a review hung in its first phase. A route through `opencode run` is in progress. Until it ships, use OpenCode 1.x, Claude Code, Codex or pi. OpenCode 1.x is unchanged.
* **`pr=<n>` (`--pr`):** a review now refuses to start when HEAD does not hold that PR's head, for example when it is run from `main`. It suggests `gh pr checkout <n>` instead. A HEAD that is ahead of the PR's head (fixes not pushed yet) is still reviewed, with a note to push before publishing. If gh can't be reached, the review runs as before, with a note.


### Bug Fixes

* **opencode:** refuse craft's tools up front on OpenCode 2.x ([757bb69](https://github.com/gurinderu/craft/commit/757bb6967b723ddcb3c3eda3fcec5b38755b6a22))
* **review:** refuse pr= when HEAD doesn't hold the PR's head ([f96a964](https://github.com/gurinderu/craft/commit/f96a964997f20fbba7f11c6445316177de1dcf78))

## [0.50.0](https://github.com/gurinderu/craft/compare/v0.49.1...v0.50.0) (2026-11-11)


### ⚠ Behaviour changes on upgrade

* **OpenCode: rerun `integrations/opencode/install.sh` after upgrading.** The plugin is now one module that loads on OpenCode 1.x and 2.x. Rerunning the script does three things:
  - it relinks the plugin as the file `plugins/craft-rust.ts`, because 1.x never loaded the old directory link;
  - it installs the plugin's dependencies, because 2.x does not;
  - it links the new `review-task` agent and `/review` command, and removes stale links of its own.

  Without the rerun, `/review` refuses to start. On 2.x the work hook's lines appear inside the user's message text.
* **OpenCode: new `/review` command (the `review` tool).** It runs the CLI review, one child session per task, nested under the caller and on the caller's model. Every task runs on a read-only agent (`rust-reviewer` or `review-task`). It has not yet been seen answering with a real model.
* **Codex:** the start and work hooks now send a review request to the new `craft:codex-review` skill, which runs the review through `codex exec`. If the command can't run, the review is done by hand. The route has not yet been seen in a real Codex session. The skill is not linked into OpenCode.
* **pi:** install craft as a pi package (`pi install git:github.com/gurinderu/craft@v0.50.0`) and run the `craft-review` skill. Tasks run with no write tool and with `--no-approve --no-extensions --no-mcp`. pi has no sandbox, so bash is not contained. One review has been seen running end to end from a checkout.
* **The Codex, pi and OpenCode drivers** stop with a "log in" message when the host is not logged in. When a run is cut short (INCOMPLETE anywhere in the verdict), they exit 1 and print what the agents last wrote. A run with nothing to review exits 0. The Claude Code Workflow is unchanged.
* `craft review comment` without `--pr` posts to the PR the run's chain recorded.


### Features

* **codex:** run craft:review from Codex through a Node driver of the craft CLI ([cd9b81a](https://github.com/gurinderu/craft/commit/cd9b81ad3db269eb3cc25ab01a31e85f32c78f34))
* **opencode:** drive craft's review from OpenCode through child sessions ([b2a6e29](https://github.com/gurinderu/craft/commit/b2a6e29ab1bb07622838951035bdc9cf5f3993ab))
* **opencode:** load and run the plugin on OpenCode 1.x and 2.x ([1ee47ec](https://github.com/gurinderu/craft/commit/1ee47ecd115a4cfad215f97c640068684c2fe386))
* **opencode:** run the review on the shared task runner, read-only and nested ([463e002](https://github.com/gurinderu/craft/commit/463e0021441ad0a42079f13cf746dfc9403053de))
* **pi:** run craft:review from pi through a Node driver of the craft CLI ([d32eb81](https://github.com/gurinderu/craft/commit/d32eb816baeb45660d9a81b7bd44f2d222695afb))


### Bug Fixes

* **codex:** file the review's unfinished runs, say lost telemetry, mark the route unobserved ([079b500](https://github.com/gurinderu/craft/commit/079b500ae9abe4f7d8aeabd25d0724d3107625ca))
* **codex:** leave a failed task to the binary's retries, abandon only a late one ([c53240e](https://github.com/gurinderu/craft/commit/c53240e42b0cd39eaecae47a49d9fd0cb4f58256))
* **codex:** withhold an unfinished run's record only for a resume of an unknown repository ([d01c539](https://github.com/gurinderu/craft/commit/d01c53958fa48934caa936c3f532db7287c4e05e))
* **craft-bin:** send X-GitHub-Api-Version to the GitHub API only ([9f47296](https://github.com/gurinderu/craft/commit/9f47296ff7bb3e50a1ef1e3a4d00d73900f67b0f))
* nest the audit and triage sessions, keep codex-review out of OpenCode, correct pi notes ([93c29d5](https://github.com/gurinderu/craft/commit/93c29d5b1726a3d205e32da591e718060aacdc7e))
* **opencode:** one child-run unit, stopped at its deadline, with a rust-reviewer fallback ([888bd27](https://github.com/gurinderu/craft/commit/888bd27a24e8ebfe9e48a3e2240cbf6d93332eca))
* **opencode:** re-read a still-loading agent list, own links by their resolved target ([bb5563e](https://github.com/gurinderu/craft/commit/bb5563e35a40eda887787fe1ed63244db0ec2ca5))
* **opencode:** refuse a review without review-task and keep install.sh current on upgrade ([a5c0afd](https://github.com/gurinderu/craft/commit/a5c0afd61fe3273512762e065258a169fe4eae98))
* **opencode:** trust only a non-empty agent list, keep foreign and dev trees, match both checkout spellings ([e457a2c](https://github.com/gurinderu/craft/commit/e457a2c11a8698ffaeec85d4e461f603b9cda9e2))
* **pi:** leave failed tasks to the binary, stop on a missing login, point at the skills ([c0d0889](https://github.com/gurinderu/craft/commit/c0d08896ddbac2250ba8471bd9abdf36df9c918a))
* **pi:** match the answer fences with literal patterns ([d5d826a](https://github.com/gurinderu/craft/commit/d5d826acff07a86dcfa5c5a65241e63f3577df5b))
* **pi:** read the answer from its own fence, anchored to line starts ([04ec43c](https://github.com/gurinderu/craft/commit/04ec43c9bff01d527d9e324ac59f156e214daef8))
* **pi:** take the answer from pi's output and keep task processes isolated ([daf5392](https://github.com/gurinderu/craft/commit/daf53921d6563bd40bbb824077242bbe19c35dd5))
* **review:** exit 1 on any run cut short, 0 on nothing to review ([7a2362f](https://github.com/gurinderu/craft/commit/7a2362fccbf427c73bc292985bf0b34bf976bc0a))
* **review:** post after the fact on the PR that named a detached run's chain ([ae0a6f0](https://github.com/gurinderu/craft/commit/ae0a6f0f2ef722210974464a1237dfe2855fe7b8))
* **review:** refuse pr= beside gateOnly=true instead of dropping it ([3f05ee9](https://github.com/gurinderu/craft/commit/3f05ee9e6cfcb4fae89a7e53797a31a1f754a97a))
* **review:** say a pull request is consulted when a detached run is unchained ([4de551f](https://github.com/gurinderu/craft/commit/4de551f7bd32927fe4d6301cc839eb090ca21862))
* **review:** say what dead agents wrote, exit 1 on INCOMPLETE, read argv as an object ([8f575b9](https://github.com/gurinderu/craft/commit/8f575b9c97e85924c395bfad596181b01a633ab1))

## [0.49.1](https://github.com/gurinderu/craft/compare/v0.49.0...v0.49.1) (2026-11-10)


### Bug Fixes

* **init:** name the refusal of a held CI entry in --propose ([719b8e7](https://github.com/gurinderu/craft/commit/719b8e7af8067dad6ae3f8f94f294c35b61ad0b1))
* **init:** name why a held CI entry can't be kept in --propose ([5923954](https://github.com/gurinderu/craft/commit/59239548bf3ce4dc661b17a6eaa0d14f879cace0))
* **init:** share the gate's skip reason with --propose as unusable ([9883981](https://github.com/gurinderu/craft/commit/988398157a5bd66d74aff80abdd4bf9b38354ce7))

## [0.49.0](https://github.com/gurinderu/craft/compare/v0.48.0...v0.49.0) (2026-11-10)


### ⚠ Verdict changes on upgrade

* A review no longer gives Approve when a gate signal it asked for stays unknown. That happens when a tool is missing, clippy runs past the gate's 300 s budget (a cold cargo build can), or `nix flake check` hits a machine or network fault. The verdict is then at most Warning, and the line says "the gate was not established locally" and names the CI it saw. A gate with nothing to establish (no Cargo package holds the changed files; a Nix change without a flake whose linters ran clean) and a gate switched off with `gate=false` still Approve.
* A green CI check never passes a gate signal, in the binary or in the agent-run review (the rust-review and nix-review skills, the Rust/Nix agents in both deliveries). A red check that runs the signal blocks, even with no local tool.
* The security scan gives Approve only when all its tools ran locally clean. A partial scan is at most Warning.
* In rust-audit, an unknown gate dimension reads Warning instead of INCOMPLETE.


### Features

* chain a detached HEAD's review rounds on its pull request's head branch ([71552e6](https://github.com/gurinderu/craft/commit/71552e662cd7bed068b58b8139ca66c4db37febd))


### Bug Fixes

* cap the verdict at Warning when an asked gate stays unknown ([046bc0a](https://github.com/gurinderu/craft/commit/046bc0a6c33bb3f55b129df166439f61c0ea0f5a))
* CI informs and never certifies, in the agent-run review too; an unestablished gate gives Warning ([b9f36f5](https://github.com/gurinderu/craft/commit/b9f36f56b76cc1209aadcc0110789fa0fa6ad079))
* count a Nix linter as run only on a well-formed answer ([a22d523](https://github.com/gurinderu/craft/commit/a22d523c90111fae1f2335600b7a1430544afd2b))
* fetch the craft binary through the REST API when the release download URL fails ([609d7a3](https://github.com/gurinderu/craft/commit/609d7a33965521ae09c1e824dc99e5d05ecabc30))
* give an unestablished gate Warning, not INCOMPLETE, in the review skills and agents ([49dc573](https://github.com/gurinderu/craft/commit/49dc57373c09b647e15c111260aca1900c03619c))
* keep a gate with nothing to establish from capping the verdict ([d41b45b](https://github.com/gurinderu/craft/commit/d41b45bccd4697a767a5a3ef617478b703a7ac20))
* key a fork PR's detached chain on owner:branch and comment on the PR that named it ([f31a395](https://github.com/gurinderu/craft/commit/f31a3957323b095174a2acfe647b5ffd240e3c20))
* leave a flakeless Nix gate unknown when a linter did not run ([2418c96](https://github.com/gurinderu/craft/commit/2418c967aef3f0ea10ace71f66fe7eb7078a323f))
* let a green CI check inform the agent-run gate, never pass it ([7627528](https://github.com/gurinderu/craft/commit/76275289a4f09bd33a771f3c972c218bbd55a055))
* let a red CI audit or deny check block the security scan with no local tool ([a66171b](https://github.com/gurinderu/craft/commit/a66171b63a5aec846434b0e1076810b3e60a8341))
* make a red CI miri check UB-found even when Miri cannot run locally ([938d53d](https://github.com/gurinderu/craft/commit/938d53d26ce4f3092e38b73dedf66a550f15db3a))
* name a CI map check by a job name's literal part, not its unexpanded expression ([ae0ec27](https://github.com/gurinderu/craft/commit/ae0ec27a0e88712be3355083f775de508ed29da1))
* propose a matrix job's check by its literal prefix and refuse colliding CI map checks ([976f782](https://github.com/gurinderu/craft/commit/976f782fc3d83d34458753923ebb6a2947495641))
* read a verdict from the token that opens its line ([8b97b3b](https://github.com/gurinderu/craft/commit/8b97b3bd8b498b03f5e2da26af5b40c6b73f3db1))
* refuse a CI map check that collides with a sibling in any workflow ([b67e2f8](https://github.com/gurinderu/craft/commit/b67e2f82216ae843b2557fe949701a97957e6b10))
* refuse a CI map check that collides with a sibling job or names one expanded run ([5747a18](https://github.com/gurinderu/craft/commit/5747a18a14e4ca51435477d72c10c9b14d9ef0e1))
* show a Nix linter that broke on a later file as broken only, not also local ([4710ebb](https://github.com/gurinderu/craft/commit/4710ebb74a94a999bd0c39cf995335b623a1e0a4))
* three small debts: the ETXTBSY test race, a parity-file row, one statix state per linter ([3a40b4b](https://github.com/gurinderu/craft/commit/3a40b4b8ff84d60abb4df165fe473d618d84591a))
* treat a 429 as transient and retry a refused API token anonymously ([0ee0970](https://github.com/gurinderu/craft/commit/0ee097093fc9184d65f163afbb25a166560b8073))

## [0.48.0](https://github.com/gurinderu/craft/compare/v0.47.0...v0.48.0) (2026-11-10)


### ⚠ BREAKING CHANGES

* `craft:review` is now the driver of the Rust CLI and the only review. The workflows `craft:adversarial-review`, `craft:cli-review`, `craft:rust-review` and `craft:nix-review` are removed: run `craft:review` (rust-audit nests it).
* The JS review engine's arguments are gone (`languages`, `deadlineMs`, `files`, `maxRetries`, `unitBatches`, `_memory` and others). A run given one of them stops INCOMPLETE.
* The memory skill's `record-external` and `discover-externals` verbs are removed, and `external` memory records no longer feed the review's sources. `craft init --propose` imports them into the reviewer profile as candidates.
* When the gate cannot build the head, a green CI check no longer passes it. Through the CI map in the reviewer profile (`craft init --propose`), green is reported and red blocks.


### Features

* make the Rust CLI driver the only review ([3665d47](https://github.com/gurinderu/craft/commit/3665d476))
* read the head's CI for the gate when cargo cannot build it ([b3c7c20](https://github.com/gurinderu/craft/commit/b3c7c207a55e8dfb29ecda5d9b1a668dd4965bf2))
* take the head's CI for the gate when cargo cannot build it ([500e892](https://github.com/gurinderu/craft/commit/500e8923343f8bb6c438703957cbddcc73bcc87d))


### Bug Fixes

* **ci:** move the plugin branch only after the release binaries are attached ([49de1b5](https://github.com/gurinderu/craft/commit/49de1b50bc4de9223b9764c28278ab95d9b1e2cc))
* ground a CI map entry only on a whole command whose failure fails its job ([59450a5](https://github.com/gurinderu/craft/commit/59450a5c70c1b1cbc48e708e4420a1abe3f9415d))
* hash every file a CI map entry rests on and keep held entries' hashes ([47400e9](https://github.com/gurinderu/craft/commit/47400e97a0360b4534565b97a02ac3f7a5c8a530))
* read CI only for a clean tree, per check suite and whole ([c9afcae](https://github.com/gurinderu/craft/commit/c9afcaedd5a860d1ad95f84aae2022c8651b9fec))
* release blockers for 0.48.0: binaries before the plugin branch, a named harness refusal ([450e642](https://github.com/gurinderu/craft/commit/450e6423e41da0e3ffcb5fecd640a873099f3e19))
* report a green CI check without passing the gate ([6e60846](https://github.com/gurinderu/craft/commit/6e60846f5e5938f89634e43b8d83f0e338fd40f2))
* require a CI map entry's command in its job or a listed source ([082efc9](https://github.com/gurinderu/craft/commit/082efc983e50aa9ce92875c768a6d1888c3a0371))
* say plainly when the harness refused a craft command ([5bb4c22](https://github.com/gurinderu/craft/commit/5bb4c22679640ae12f80c88f33292a93baded98b))
* spell the allow rule as the refused command spells the binary ([a2cebd1](https://github.com/gurinderu/craft/commit/a2cebd1c46c7cec63f7ee5f79edbd1b885af7333))

## [0.47.0](https://github.com/gurinderu/craft/compare/v0.46.0...v0.47.0) (2026-11-09)


### Features

* **cli:** publish a finished run's findings on its PR after the fact ([7b516ec](https://github.com/gurinderu/craft/commit/7b516ecacc1f500b5f8c3040d64afc17a1aa2ec9))
* **cli:** publish a finished run's findings on its PR after the fact ([e295611](https://github.com/gurinderu/craft/commit/e2956116627077ca7c10494ce8ae9a38b6523dfe))


### Bug Fixes

* **cli:** harden publishing after the fact against review findings ([3d9a68c](https://github.com/gurinderu/craft/commit/3d9a68cafe710f12d91b8f9108dc1e8fd7879588))

## [0.46.0](https://github.com/gurinderu/craft/compare/v0.45.0...v0.46.0) (2026-11-09)


### Features

* **rust-audit:** nest the CLI review per crate and run the mechanical gate once ([8367833](https://github.com/gurinderu/craft/commit/83678333c4c7e7ff1a7f0ba61206999a411feb3e))
* **rust-audit:** nest the CLI review per crate and run the mechanical gate once ([8bb98ed](https://github.com/gurinderu/craft/commit/8bb98edecd45a2ae1d2005242eb762578fd09cdf))
* **rust-audit:** run the gate first and hand its seeds to the per-crate reviews ([30f59a8](https://github.com/gurinderu/craft/commit/30f59a83aefd8f80fda702d5a1d8d447ffa9debe))


### Bug Fixes

* **cli:** file a run's record through a located plugin root and from the run directory ([1e401b5](https://github.com/gurinderu/craft/commit/1e401b5921eafa4f80cddd79f6acd7472b95f600))
* **cli:** file a run's telemetry through a plugin root even when the binary is given alone ([be6c0c4](https://github.com/gurinderu/craft/commit/be6c0c4c92c000f8ca94e604cfc82579939eaa3e))
* **cli:** file the run record from the run directory, and tell a gone working directory from a missing program ([db034d6](https://github.com/gurinderu/craft/commit/db034d60c95365fe9f575b368d4ac8849f2fca31))
* **cli:** key a record filed after its worktree is gone as the live run's, and replace an uninstalled plugin root ([618f78e](https://github.com/gurinderu/craft/commit/618f78eed2bd538fe8863bc00dd18bb396e3efa5))
* **cli:** use a located plugin root only to file the run, and re-file a record with the identity the run had ([2432705](https://github.com/gurinderu/craft/commit/243270537a3b704b6c32a2aa1d946c393d3f61cc))
* **review:** a verifier stating the behaviour intended backs no intent-unmet ([6871b9f](https://github.com/gurinderu/craft/commit/6871b9f26c9cf85700c9c6050e553906f765efb8))
* **review:** name no confirmed harm level with "none", not a nullable enum ([15b11bc](https://github.com/gurinderu/craft/commit/15b11bc147a21dae7587c0f066c0a75be080887d))
* **review:** raise only on a verified harm level, not a confirmed effect ([0b2b29c](https://github.com/gurinderu/craft/commit/0b2b29c3052ec7da0360a167689b5d7788dd8d9d))
* **review:** raise only on a verified harm level; intended behaviour is not intent-unmet ([3bfc256](https://github.com/gurinderu/craft/commit/3bfc2566c02be293a8fd2fe7291095fcd6db2a34))
* **rust-audit:** lift each nested review's applied count; lift memory only where a review applied some ([5315a4b](https://github.com/gurinderu/craft/commit/5315a4bb03236e7ea8f9c10f9507e6b278893e1e))
* **rust-audit:** lift the nested reviews' memory part; say gate gaps and by-design skips apart ([ddc76da](https://github.com/gurinderu/craft/commit/ddc76da0c9cb53c92fb1d663cca783bc9ab5b25b))

## [0.45.0](https://github.com/gurinderu/craft/compare/v0.44.0...v0.45.0) (2026-11-09)


### Features

* **cli:** the craft binary files cli-review's telemetry itself ([ca02ef4](https://github.com/gurinderu/craft/commit/ca02ef4f0f94e5243c26f568f35d75a577fdec7b))
* **cli:** the craft binary files cli-review's telemetry itself ([22a8afa](https://github.com/gurinderu/craft/commit/22a8afa2e40659304cc588f23717713113d0c230))


### Bug Fixes

* **cli:** keep a stopped part's record until it lands; cost only from the run's own filings ([0ee3548](https://github.com/gurinderu/craft/commit/0ee3548c97431fb884aca8bd7aa5493c3203af81))
* **cli:** match a cli-review record's cost by what its filing says, not by step label alone ([3373192](https://github.com/gurinderu/craft/commit/3373192c56adfccfb1976de8f132fee56481dce7))
* **cli:** name cargo's root cause when clippy exits with no compiler error ([1e3d768](https://github.com/gurinderu/craft/commit/1e3d76839e0704c9b7d0d42b2ab5bed4eb9bdb53))
* **cli:** no second record for a lost submit; file a stopped run's record on resume ([cb25091](https://github.com/gurinderu/craft/commit/cb25091b288ba79f8ee2974e1b1de8910ae2c52a))

## [0.44.0](https://github.com/gurinderu/craft/compare/v0.43.0...v0.44.0) (2026-11-08)


### Features

* **cli:** cli-review files a run record, a Verdict block and names uncovered files ([#335](https://github.com/gurinderu/craft/issues/335)) ([ad27761](https://github.com/gurinderu/craft/commit/ad277615a1d8bfe7d64cced4f2c4e513619efb40))
* **cli:** craft init and integration-point sources in the CLI review ([#341](https://github.com/gurinderu/craft/issues/341)) ([1c186ae](https://github.com/gurinderu/craft/commit/1c186aea99728ed6bb3641aed834a937780afccc))
* **cli:** memory judges, re-review red team and memory externals in craft init ([#342](https://github.com/gurinderu/craft/issues/342)) ([3c3db7a](https://github.com/gurinderu/craft/commit/3c3db7acd3aea08b15c3a607c6d0a80db75bdf8c))
* **cli:** Nix and general-language profiles in one CLI review run ([#337](https://github.com/gurinderu/craft/issues/337)) ([044ba56](https://github.com/gurinderu/craft/commit/044ba569f7ca17111332cfed3b57c809b82f9729))
* **cli:** optional lenses, nested runs, refusals and a Findings answer for the swap ([#348](https://github.com/gurinderu/craft/issues/348)) ([a8727cb](https://github.com/gurinderu/craft/commit/a8727cb336c881c5f6eb98bd40696bbc5e131c0f))
* **cli:** path scope, the usage-limit stop and run= resume in the CLI review ([#346](https://github.com/gurinderu/craft/issues/346)) ([051a641](https://github.com/gurinderu/craft/commit/051a641975be72406e651d60308e6f7fbb789957))
* **cli:** project memory, prior decisions and strict mode in the CLI review ([#340](https://github.com/gurinderu/craft/issues/340)) ([0b1aaf5](https://github.com/gurinderu/craft/commit/0b1aaf5a209210a908b4e2ecc3d5b0258cb6b450))
* **cli:** publish findings on the PR from the CLI review ([#347](https://github.com/gurinderu/craft/issues/347)) ([5e14c2e](https://github.com/gurinderu/craft/commit/5e14c2e29f2ee0ddc4bbb983fe36b434e1734406))
* **cli:** re-review rounds — chain, delta, prior adjudication and carry-check ([#339](https://github.com/gurinderu/craft/issues/339)) ([4553e28](https://github.com/gurinderu/craft/commit/4553e284654beee46e937efc6074c3a579986993))
* **cli:** run telemetry in the engine's shape and a per-agent deadline ([#350](https://github.com/gurinderu/craft/issues/350)) ([2598189](https://github.com/gurinderu/craft/commit/25981892222427fbf57c52e78f3b12e6a360ea66))
* **cli:** the completeness critic and the repository's own reviewing agents as extra lenses in the CLI review ([#344](https://github.com/gurinderu/craft/issues/344)) ([3fb267d](https://github.com/gurinderu/craft/commit/3fb267d29fccad80b2bce9c448977cd2c3752c03))
* **cli:** the review gate and the metrics-backed complexity lens in the CLI ([#343](https://github.com/gurinderu/craft/issues/343)) ([b3d7c2e](https://github.com/gurinderu/craft/commit/b3d7c2ef6abc9f3360f1e0aa86e91118b1d7a816))
* **cli:** unit mode and normal-mode directory slicing in the CLI review ([#345](https://github.com/gurinderu/craft/issues/345)) ([624f614](https://github.com/gurinderu/craft/commit/624f6143d7bcad2544e97d48aa287ce31030fec3))
* **runs:** read CLI review runs as their own chain; the CLI owns its parity files ([#349](https://github.com/gurinderu/craft/issues/349)) ([ab72c58](https://github.com/gurinderu/craft/commit/ab72c58c3f583e664ea3aa1d1e6e1815cae9012d))


### Bug Fixes

* **cli:** refuse a resume over a moved checkout; order rounds by start ([#351](https://github.com/gurinderu/craft/issues/351)) ([c5081c9](https://github.com/gurinderu/craft/commit/c5081c90048ecb7db2efbd05f38a422e0a3a41f7))

## [0.43.0](https://github.com/gurinderu/craft/compare/v0.42.1...v0.43.0) (2026-11-07)


### Features

* **cli:** run the lens tasks on the Rust reviewer agent ([#331](https://github.com/gurinderu/craft/issues/331)) ([8017147](https://github.com/gurinderu/craft/commit/8017147de48f5864baada225e72d316c316c6a92))

## [0.42.1](https://github.com/gurinderu/craft/compare/v0.42.0...v0.42.1) (2026-11-07)


### Bug Fixes

* **marketplace:** install the Claude Code plugin from its release branch ([#329](https://github.com/gurinderu/craft/issues/329)) ([f3862f8](https://github.com/gurinderu/craft/commit/f3862f8b30c5d5a3866281b5633f7ca73b7708aa))

## [0.42.0](https://github.com/gurinderu/craft/compare/v0.41.0...v0.42.0) (2026-11-07)


### Features

* **cli:** the full Rust review in the step protocol — scout, lens rounds, dedup, verifier panel ([#325](https://github.com/gurinderu/craft/issues/325)) ([9116ed5](https://github.com/gurinderu/craft/commit/9116ed543da3139e114097f21ab484e73b2dabc1))

## [0.41.0](https://github.com/gurinderu/craft/compare/v0.40.1...v0.41.0) (2026-11-06)


### Features

* **cli:** scaffold the craft Rust CLI workspace ([#321](https://github.com/gurinderu/craft/issues/321)) ([0e1c558](https://github.com/gurinderu/craft/commit/0e1c5583906e1c2b2daec0d3278c8ee076d23298))
* **cli:** the review step protocol and the cli-review workflow driver ([#323](https://github.com/gurinderu/craft/issues/323)) ([b1e6b11](https://github.com/gurinderu/craft/commit/b1e6b116fefaf98e0a8949439d79c81742520ea2))
* **release:** build the craft CLI per release and fetch it in cli-review ([#324](https://github.com/gurinderu/craft/issues/324)) ([e589792](https://github.com/gurinderu/craft/commit/e589792d9f549f582151e6d7c992eb6ff9a59f3a))

## [0.40.1](https://github.com/gurinderu/craft/compare/v0.40.0...v0.40.1) (2026-11-06)


### Performance Improvements

* **review:** service steps run on a minimal craft agent without project instructions ([#318](https://github.com/gurinderu/craft/issues/318)) ([406292a](https://github.com/gurinderu/craft/commit/406292a4b05a9f522dd0d25a82a85a39c0c98a4b))

## [0.40.0](https://github.com/gurinderu/craft/compare/v0.39.1...v0.40.0) (2026-11-04)


### Features

* **memory:** an external record may carry a human-stated version ([#316](https://github.com/gurinderu/craft/issues/316)) ([d632beb](https://github.com/gurinderu/craft/commit/d632bebaadd7a6e9281aaa7c52ae4ec9c73a7a57))

## [0.39.1](https://github.com/gurinderu/craft/compare/v0.39.0...v0.39.1) (2026-11-04)


### Bug Fixes

* **memory:** flake.lock is not a deployment manifest for external discovery ([#314](https://github.com/gurinderu/craft/issues/314)) ([aed4977](https://github.com/gurinderu/craft/commit/aed49778c86ba4c621ecc51683b4f44684aa06d8))

## [0.39.0](https://github.com/gurinderu/craft/compare/v0.38.0...v0.39.0) (2026-11-04)


### Features

* **memory:** discover external systems from deployment manifests ([#311](https://github.com/gurinderu/craft/issues/311)) ([887efdd](https://github.com/gurinderu/craft/commit/887efddc4d3e8598b551d97de24f1fd39bfaafff))


### Bug Fixes

* **review:** external candidates on inert diffs, no self candidates, nested discovery handoff ([#313](https://github.com/gurinderu/craft/issues/313)) ([22f4bf9](https://github.com/gurinderu/craft/commit/22f4bf9e24da5dc17f7bd6f57b48f31cf4a3c9c8))

## [0.38.0](https://github.com/gurinderu/craft/compare/v0.37.1...v0.38.0) (2026-11-03)


### Features

* **adversarial-review:** lenses read an external system's source at the deployed version ([#310](https://github.com/gurinderu/craft/issues/310)) ([9033499](https://github.com/gurinderu/craft/commit/90334991a150cd1bd5a9ff6888465d7bf6a55fd5))
* **logging:** the logger reads the run record from its own transcript; the model no longer copies it ([#307](https://github.com/gurinderu/craft/issues/307)) ([6450321](https://github.com/gurinderu/craft/commit/64503210a9980e1bdc5824ddba0d67fa911ebbc0))
* **review:** lenses read an external system's source at the deployed version ([#309](https://github.com/gurinderu/craft/issues/309)) ([b1e28c9](https://github.com/gurinderu/craft/commit/b1e28c9240f537a9fba190fdd5d5630b96c23ec6))

## [0.37.1](https://github.com/gurinderu/craft/compare/v0.37.0...v0.37.1) (2026-11-02)


### Bug Fixes

* **review:** a suspected finding against a memory record goes to the reviewer, not posted as a defect ([#305](https://github.com/gurinderu/craft/issues/305)) ([3df6479](https://github.com/gurinderu/craft/commit/3df6479608041c6a7f7facb85f019826fe26a426))

## [0.37.0](https://github.com/gurinderu/craft/compare/v0.36.1...v0.37.0) (2026-10-30)


### Features

* **review:** lenses learn the repository's rule files from the scout and grep them ([#300](https://github.com/gurinderu/craft/issues/300)) ([d2bade2](https://github.com/gurinderu/craft/commit/d2bade25f74dc6dd1ba090f320345771754433e6))
* **review:** one review entry on any language; a project reviewer's dispatch runs it too ([#302](https://github.com/gurinderu/craft/issues/302)) ([0183c5f](https://github.com/gurinderu/craft/commit/0183c5f7c6fbc7e5888a6038a39e2e9cfeeb0287))


### Bug Fixes

* **logging:** a telemetry warning is read only off relayed logger-script lines ([#296](https://github.com/gurinderu/craft/issues/296)) ([927060d](https://github.com/gurinderu/craft/commit/927060dfe65d2e1bf8f6bd7dc5687c982edd3ddd))
* **logging:** recover puts a record back from its parts ([#298](https://github.com/gurinderu/craft/issues/298)) ([28d627c](https://github.com/gurinderu/craft/commit/28d627c01a3acc243bc3110a8c96e5751a36e62e))
* **logging:** teach enrich-cost after every review launch path ([#297](https://github.com/gurinderu/craft/issues/297)) ([856b04c](https://github.com/gurinderu/craft/commit/856b04c48fab24c045699542eacbca425171c0db))
* **review:** a review with no profile still binds its verdict to the reviewed head ([#303](https://github.com/gurinderu/craft/issues/303)) ([b48279c](https://github.com/gurinderu/craft/commit/b48279cdfe94b40a20f83beaade806582574d37d))
* **triage-findings:** take an absolute repo=, refuse an unusable one before any work agent ([#301](https://github.com/gurinderu/craft/issues/301)) ([d60539d](https://github.com/gurinderu/craft/commit/d60539d72d9cf7eba4a3b34ad27de0d5d8ec2d11))

## [0.36.1](https://github.com/gurinderu/craft/compare/v0.36.0...v0.36.1) (2026-10-30)


### Bug Fixes

* **review:** an unmet intent and a cited repo rule block; findings merge whole and verified harm sets severity ([#294](https://github.com/gurinderu/craft/issues/294)) ([1502634](https://github.com/gurinderu/craft/commit/1502634349e0f8989e51310b5a0c2e4217c26704))

## [0.36.0](https://github.com/gurinderu/craft/compare/v0.35.1...v0.36.0) (2026-10-29)


### Features

* **analyze:** match an external reviewer's PR findings against craft run ledgers ([#288](https://github.com/gurinderu/craft/issues/288)) ([f296c0c](https://github.com/gurinderu/craft/commit/f296c0c0d35bf2f2b60da42ac19c9deefa15c51e))
* **cost:** enrich a run's records by its Workflow run id; recover spares a live run ([#291](https://github.com/gurinderu/craft/issues/291)) ([f429308](https://github.com/gurinderu/craft/commit/f429308a167de746e8af04fee36431918f877205))
* **review:** language-independent review-rules skill, sibling sweep and harm-capped severity ([#284](https://github.com/gurinderu/craft/issues/284)) ([fb9bf8e](https://github.com/gurinderu/craft/commit/fb9bf8e68eddd09fcdbbf8f65f0cde1d6786a93f))
* **review:** units probe runs a shipped CLI instead of reasoning over shell output ([#287](https://github.com/gurinderu/craft/issues/287)) ([b21c35b](https://github.com/gurinderu/craft/commit/b21c35bf6f4568d5bcda7de1c48d53585c95f1a5))


### Bug Fixes

* **logging,shell:** the logger refusal names its cause; one shell tokenizer ([#289](https://github.com/gurinderu/craft/issues/289)) ([853deeb](https://github.com/gurinderu/craft/commit/853deeb308df8db8e04122443e60605e5c684456))
* **logging:** file a large run record in checkpoint-sized parts ([#292](https://github.com/gurinderu/craft/issues/292)) ([43c744f](https://github.com/gurinderu/craft/commit/43c744f050130aecd0252c6996bceac62f52b1ab))
* **review:** post line comments without subject_type ([#286](https://github.com/gurinderu/craft/issues/286)) ([80bfec3](https://github.com/gurinderu/craft/commit/80bfec3800193dbcdf71342467362a2f6f0fc476))
* **review:** unit-mode batches capped by a normal-review slice, one agent per lens ([#293](https://github.com/gurinderu/craft/issues/293)) ([fbb6902](https://github.com/gurinderu/craft/commit/fbb6902701bfd76a1fc64c2d6400d107f553ba66))
* **shell:** a # that starts a word comments out the rest of its line ([#290](https://github.com/gurinderu/craft/issues/290)) ([1a58da9](https://github.com/gurinderu/craft/commit/1a58da983921329b21050324aa966127cec6cc7e))

## [0.35.1](https://github.com/gurinderu/craft/compare/v0.35.0...v0.35.1) (2026-10-28)


### Bug Fixes

* **cost:** count transcript usage once per model message ([#281](https://github.com/gurinderu/craft/issues/281)) ([4128d92](https://github.com/gurinderu/craft/commit/4128d928648f19c4f24c3a559b7e6fad69a62a6c))
* **review:** stop only when a whole dispatch round died ([#279](https://github.com/gurinderu/craft/issues/279)) ([1f17ada](https://github.com/gurinderu/craft/commit/1f17ada17af918d01889f3d3169fcff3c39bbaf3))

## [0.35.0](https://github.com/gurinderu/craft/compare/v0.34.1...v0.35.0) (2026-10-27)


### Features

* **review:** choose unit batches by cost estimate ([#277](https://github.com/gurinderu/craft/issues/277)) ([901b450](https://github.com/gurinderu/craft/commit/901b4501fcbf35a0f2c0523881e1f7ac9b5e0bf8))
* **review:** experimental unit mode, off by default ([#275](https://github.com/gurinderu/craft/issues/275)) ([d1b207e](https://github.com/gurinderu/craft/commit/d1b207e455fa58b52e54fa42f7b3a8591a29fc84))
* **triage:** tell validators where a pinned dependency's source lives ([#262](https://github.com/gurinderu/craft/issues/262)) ([302fbb7](https://github.com/gurinderu/craft/commit/302fbb7b7d411eb34c2d1d7f4aedb3ddbb29bfb5))


### Bug Fixes

* **analyze-runs:** slice unfinished runs by engine and hide rebuilt twins of finished runs ([#264](https://github.com/gurinderu/craft/issues/264)) ([550495f](https://github.com/gurinderu/craft/commit/550495f1e192636093cd68b80a19e2151375e7a2))
* **opencode:** pin zod 4.6.6 through overrides for GHSA-mrhx-c7xc-m3w5 ([#265](https://github.com/gurinderu/craft/issues/265)) ([55c2a92](https://github.com/gurinderu/craft/commit/55c2a924ea84b0752f653cc6e68555002af2541d))
* **test:** keep mutation runs from writing into the checkout ([#274](https://github.com/gurinderu/craft/issues/274)) ([1df7f0d](https://github.com/gurinderu/craft/commit/1df7f0dba256f850b9cd0a99b0624c2b0e97e43a))

## [0.34.1](https://github.com/gurinderu/craft/compare/v0.34.0...v0.34.1) (2026-10-23)


### Bug Fixes

* **addressing-findings:** triage through the engine in the main session ([#259](https://github.com/gurinderu/craft/issues/259)) ([a00b43c](https://github.com/gurinderu/craft/commit/a00b43c4ef13159cc1be37f97690c229015d586a))
* **triage:** no prBase on trunk; prBase counts only beside a different base ([#261](https://github.com/gurinderu/craft/issues/261)) ([85fde92](https://github.com/gurinderu/craft/commit/85fde926843278c94019842fb234275e69830071))

## [0.34.0](https://github.com/gurinderu/craft/compare/v0.33.0...v0.34.0) (2026-10-23)


### Features

* **triage:** sift findings by project memory before validation ([#257](https://github.com/gurinderu/craft/issues/257)) ([1aa44f2](https://github.com/gurinderu/craft/commit/1aa44f2ba03f882f1402f733e5d2decc7dd99bcf))


### Bug Fixes

* **opencode:** override toml to 5.0.1 to clear high DoS advisories ([#253](https://github.com/gurinderu/craft/issues/253)) ([4de9d34](https://github.com/gurinderu/craft/commit/4de9d34bf921c57bacb4c549d84a3e041ee404c1))
* **triage:** close the release review's sift findings ([#258](https://github.com/gurinderu/craft/issues/258)) ([d627c65](https://github.com/gurinderu/craft/commit/d627c6544fce88dc15dc13b85c2d3a9d27f48e1b))

## [0.33.0](https://github.com/gurinderu/craft/compare/v0.32.2...v0.33.0) (2026-10-22)


### Features

* **hooks:** warn before pushing a PR head with no craft verdict ([#248](https://github.com/gurinderu/craft/issues/248)) ([0e82959](https://github.com/gurinderu/craft/commit/0e829597e85a6738134d507db35973db11e8a2e4))
* **review:** add a light profile and the consumer's agents as extra lenses ([#245](https://github.com/gurinderu/craft/issues/245)) ([fb7a1a5](https://github.com/gurinderu/craft/commit/fb7a1a539807ea24c23291258c093ae7faa5c879))
* **review:** catalogue the controller race and convergence blind spots ([#247](https://github.com/gurinderu/craft/issues/247)) ([3e8b262](https://github.com/gurinderu/craft/commit/3e8b262379f597177d529bdbac44180e39a57d41))
* **review:** keep the controller and contract lenses in a light pass ([#250](https://github.com/gurinderu/craft/issues/250)) ([18043d3](https://github.com/gurinderu/craft/commit/18043d35f75e81a7e406fd8968cd0eb68216ad98))


### Bug Fixes

* **hooks:** key the push warning to the commit the review read ([#251](https://github.com/gurinderu/craft/issues/251)) ([e90dc5e](https://github.com/gurinderu/craft/commit/e90dc5ebc0b2c943fd44377ab90cd46c57ef0915))
* **review:** always run the tests lens on a code change ([#243](https://github.com/gurinderu/craft/issues/243)) ([6c2b54a](https://github.com/gurinderu/craft/commit/6c2b54afb4774f7ef7bb10dfa3bc7b0f81579edc))
* **review:** discover extra lenses where they resolve and keep their failure soft ([#246](https://github.com/gurinderu/craft/issues/246)) ([ced932d](https://github.com/gurinderu/craft/commit/ced932de642cd0d6c0477dd5edcfd8d47ce2ebf1))
* **review:** never approve over dead lenses, stop on a usage limit, keep the record ([#249](https://github.com/gurinderu/craft/issues/249)) ([e77daec](https://github.com/gurinderu/craft/commit/e77daec0b40206e2102716aeea1ebf8239e15858))

## [0.32.2](https://github.com/gurinderu/craft/compare/v0.32.1...v0.32.2) (2026-10-21)


### Bug Fixes

* **hooks:** stay silent at the start of craft's own agents ([#241](https://github.com/gurinderu/craft/issues/241)) ([d436d05](https://github.com/gurinderu/craft/commit/d436d05b1e28a8f159065d36d8224afbec917b28))

## [0.32.1](https://github.com/gurinderu/craft/compare/v0.32.0...v0.32.1) (2026-10-21)


### Bug Fixes

* **hooks:** stay silent on a message from another session ([#239](https://github.com/gurinderu/craft/issues/239)) ([a3a48cf](https://github.com/gurinderu/craft/commit/a3a48cf549e5d459ed0cd422e8c3d5c6251d9877))

## [0.32.0](https://github.com/gurinderu/craft/compare/v0.31.1...v0.32.0) (2026-10-21)


### Features

* **memory:** let craft-memory pin a store of the MCP server ([#237](https://github.com/gurinderu/craft/issues/237)) ([9dfe7b1](https://github.com/gurinderu/craft/commit/9dfe7b129e13bb44fc1b30ede434919f717cff50))


### Bug Fixes

* **addressing-findings:** ask before a light re-review across a merge ([#238](https://github.com/gurinderu/craft/issues/238)) ([eeedbf1](https://github.com/gurinderu/craft/commit/eeedbf1211106d47e500dc1918f7cfd11af6f2b1))
* **addressing-findings:** re-review only the fix commits by default ([#235](https://github.com/gurinderu/craft/issues/235)) ([b7eef4f](https://github.com/gurinderu/craft/commit/b7eef4f17d5f0e65e444d7f51a80e36c51c86a1f))

## [0.31.1](https://github.com/gurinderu/craft/compare/v0.31.0...v0.31.1) (2026-10-21)


### Bug Fixes

* **hooks:** keep the other-language text from silencing later requests ([#234](https://github.com/gurinderu/craft/issues/234)) ([8987ab5](https://github.com/gurinderu/craft/commit/8987ab5aca1712478be1318ff87cd18d98792084))
* **hooks:** speak only on the human's word and gate replies on a re-review ([#232](https://github.com/gurinderu/craft/issues/232)) ([774e382](https://github.com/gurinderu/craft/commit/774e3828f3d75346ad566607b4bf755ee3f11d63))

## [0.31.0](https://github.com/gurinderu/craft/compare/v0.30.0...v0.31.0) (2026-10-21)


### Features

* **codex:** deliver craft's skills and hooks to the Codex CLI ([#228](https://github.com/gurinderu/craft/issues/228)) ([144970b](https://github.com/gurinderu/craft/commit/144970b557e3693f9dbd6504838a3a5996a44d10))
* **opencode:** speak at the moment of review work and to the subagent it is handed to ([#227](https://github.com/gurinderu/craft/issues/227)) ([a831b11](https://github.com/gurinderu/craft/commit/a831b112cdc7a81c8c6fc41b818315ac3b41e4e0))


### Bug Fixes

* **codex:** review in the session, count Codex roles, label OpenCode hook lines ([#229](https://github.com/gurinderu/craft/issues/229)) ([993b1c1](https://github.com/gurinderu/craft/commit/993b1c1be6b3562eccdaff8f40d3862398596b1c))
* **hooks:** class a request as findings work only when it is about review feedback ([#231](https://github.com/gurinderu/craft/issues/231)) ([e8ef28c](https://github.com/gurinderu/craft/commit/e8ef28cd7418b9faca73301ae1d5325c582c9057))
* **hooks:** demand the skill before the first tool call and catch colloquial PR-comment asks ([#225](https://github.com/gurinderu/craft/issues/225)) ([00fc373](https://github.com/gurinderu/craft/commit/00fc3732169596fa0997f7e6b3260ec1fe5df8f6))
* **hooks:** make the work hook persuade, per request kind ([#230](https://github.com/gurinderu/craft/issues/230)) ([4e2ee35](https://github.com/gurinderu/craft/commit/4e2ee35aa32bbd0f80989ddccfb080a4fa20d280))

## [0.30.0](https://github.com/gurinderu/craft/compare/v0.29.0...v0.30.0) (2026-10-20)


### Features

* **hooks:** speak at the moment of review work and to the subagent it is handed to ([#223](https://github.com/gurinderu/craft/issues/223)) ([7e5a1a0](https://github.com/gurinderu/craft/commit/7e5a1a08aeeff7a14da4bb50b36f54c1beed11ee))

## [0.29.0](https://github.com/gurinderu/craft/compare/v0.28.0...v0.29.0) (2026-10-20)


### Features

* **develop:** light review loop by default; a finding against project memory is a defect ([#222](https://github.com/gurinderu/craft/issues/222)) ([23d0331](https://github.com/gurinderu/craft/commit/23d0331d0b59604c487cd7ba80320f4b3c5fb8a9))
* **hooks:** SessionStart hook tells a repo's declared roles how they run craft's cycle ([#220](https://github.com/gurinderu/craft/issues/220)) ([ef9c2f9](https://github.com/gurinderu/craft/commit/ef9c2f92fb4467fc1913339a09e63f51e922160d))
* **memory:** project rules cover a class of findings, applied after the review ([#218](https://github.com/gurinderu/craft/issues/218)) ([23577f7](https://github.com/gurinderu/craft/commit/23577f7464b05aff0aa7a4c94059f5c5d664bc05))
* **review:** sort findings before posting — defects posted, doubtful ones to the reviewer ([#221](https://github.com/gurinderu/craft/issues/221)) ([876e40a](https://github.com/gurinderu/craft/commit/876e40a3334e8044c08ddea349ffcc65c5a03b85))

## [0.28.0](https://github.com/gurinderu/craft/compare/v0.27.0...v0.28.0) (2026-10-20)


### Features

* **skills:** develop — the cycle up to a PR with craft's own tools ([#211](https://github.com/gurinderu/craft/issues/211)) ([69f7c5b](https://github.com/gurinderu/craft/commit/69f7c5ba5ac87081f8eaba491a9c4225798884eb))


### Bug Fixes

* **test:** let the weekly mutation run reach its report ([#213](https://github.com/gurinderu/craft/issues/213)) ([2621082](https://github.com/gurinderu/craft/commit/2621082910f06546e9b45bdc2a314e0697ab0ce5))

## [0.27.0](https://github.com/gurinderu/craft/compare/v0.26.0...v0.27.0) (2026-10-19)


### Features

* **run-record:** the run record carries what memory recall brought, and analyze-runs reports it ([#207](https://github.com/gurinderu/craft/issues/207)) ([2718a3e](https://github.com/gurinderu/craft/commit/2718a3ef7221c851d616d5b3e7dd3dc8f9e9774a))


### Bug Fixes

* **review:** a review launched on the trunk says so, and its empty-diff record keeps the base ([#209](https://github.com/gurinderu/craft/issues/209)) ([d5f87b2](https://github.com/gurinderu/craft/commit/d5f87b2898426917bf40180507a8d1e9585c6f9e))

## [0.26.0](https://github.com/gurinderu/craft/compare/v0.25.2...v0.26.0) (2026-10-17)


### Features

* **analyze-runs:** a resumed run's second record is folded into one run, and the report says so ([#206](https://github.com/gurinderu/craft/issues/206)) ([9faac59](https://github.com/gurinderu/craft/commit/9faac59c8d9197d3b0e20701bd4fe81f9ab5bb89))
* **review:** the run record counts confirmed findings by the lens round that found them ([#204](https://github.com/gurinderu/craft/issues/204)) ([2a367fa](https://github.com/gurinderu/craft/commit/2a367fa52fe8aefa59b4794913aa12e5d14fd482))


### Bug Fixes

* **logging:** re-ask a logger that missed its structured answer; a store write recognises its own retry ([#203](https://github.com/gurinderu/craft/issues/203)) ([e47adef](https://github.com/gurinderu/craft/commit/e47adef61db63a493a5e33a70c19061cb593f5a9))

## [0.25.2](https://github.com/gurinderu/craft/compare/v0.25.1...v0.25.2) (2026-10-16)


### Bug Fixes

* **review:** the final run record leaves its ledger to the shards that already landed ([#201](https://github.com/gurinderu/craft/issues/201)) ([1561599](https://github.com/gurinderu/craft/commit/1561599cbcd1a9b046ef6df0255ec4323da7ba3a))

## [0.25.1](https://github.com/gurinderu/craft/compare/v0.25.0...v0.25.1) (2026-10-16)


### Bug Fixes

* **memory:** the ledger title fallback names a live row as one whose disposition is not closed ([#193](https://github.com/gurinderu/craft/issues/193)) ([60b5c0c](https://github.com/gurinderu/craft/commit/60b5c0c6e4b4096981e6dd30d5c1a538be8685c6))
* **memory:** the nested review under an audit counts the launcher's records by the audit's own K ([#197](https://github.com/gurinderu/craft/issues/197)) ([0599466](https://github.com/gurinderu/craft/commit/05994660435abb7b4cea8e1313c111dba3d285ad))
* **review:** a re-review does not absorb a fresh tool finding into a prior the tool tells apart ([#195](https://github.com/gurinderu/craft/issues/195)) ([62c3724](https://github.com/gurinderu/craft/commit/62c37248746a4f3342d841310043dfcca448efaa))
* **review:** re-review rows carry the tool: label; triage takes the only listed title only where one finding is printed; the ledger fallback counts live rows ([#191](https://github.com/gurinderu/craft/issues/191)) ([3e0f57a](https://github.com/gurinderu/craft/commit/3e0f57a9fedf84403c14b8770fddc4b860f2c602))
* **review:** the ledger keeps a tombstone per binding for a tool finding, and a return is matched to its own binding ([#196](https://github.com/gurinderu/craft/issues/196)) ([ec59641](https://github.com/gurinderu/craft/commit/ec59641aceae67b4f55702b03117805e9c9dc42e))

## [0.25.0](https://github.com/gurinderu/craft/compare/v0.24.4...v0.25.0) (2026-10-14)


### Features

* **review:** the report lists the verbatim titles of tool findings naming no rule; decisions take their title from that list ([#187](https://github.com/gurinderu/craft/issues/187)) ([5608efb](https://github.com/gurinderu/craft/commit/5608efbc784b6678ee25f187a61de3f899f1a80a))


### Bug Fixes

* **memory:** a finding the cut note only counts is named by the rule-less note; decisions take the seed's title from the review ledger row; rust-review states when the title decides ([#186](https://github.com/gurinderu/craft/issues/186)) ([71a7a81](https://github.com/gurinderu/craft/commit/71a7a8166244c27633fdc6ffdda08b0bfcabe73d))
* **memory:** a gate tool's finding naming no rule is told apart by its title ([#183](https://github.com/gurinderu/craft/issues/183)) ([6795057](https://github.com/gurinderu/craft/commit/67950571cba42a758373abae4e5eb5c90d0bba0e))
* **memory:** a sourceless tool seed without toolRule is told apart by title; the past-the-bound note no longer promises the title rule ([#181](https://github.com/gurinderu/craft/issues/181)) ([f922a33](https://github.com/gurinderu/craft/commit/f922a33e1b523290263a295af041083d9405835e))
* **memory:** same-title matches name their real reason; gate prompts ask for verbatim tool titles ([#184](https://github.com/gurinderu/craft/issues/184)) ([e9f3bed](https://github.com/gurinderu/craft/commit/e9f3bedda66e5501393278d87b5f55589449b8b6))
* **memory:** the rule-less note never names a finding the cut note named and says which pairs went unjudged; tests for its counting; skills and REALITY carry the verbatim-title rule ([#185](https://github.com/gurinderu/craft/issues/185)) ([821989d](https://github.com/gurinderu/craft/commit/821989d909af5c961831ac799c1c7c721d62546b))
* **review:** verbatim tool titles cover Suspected and Regressed on a re-review; the re-review synthesis prints Suspected ([#189](https://github.com/gurinderu/craft/issues/189)) ([5ed2958](https://github.com/gurinderu/craft/commit/5ed2958b4aa8fda03dc5ef00e73c5b9bc7fb5de7))

## [0.24.4](https://github.com/gurinderu/craft/compare/v0.24.3...v0.24.4) (2026-10-08)


### Bug Fixes

* **memory:** a tool finding matches its record by the tool's own rule name (toolRule) ([#177](https://github.com/gurinderu/craft/issues/177)) ([d44cf11](https://github.com/gurinderu/craft/commit/d44cf11e16145472f062d8a29faaf5ef025cbac0))
* **memory:** deadnix and fmt findings match by lens and line; the report labels the tool rule ([#179](https://github.com/gurinderu/craft/issues/179)) ([7647268](https://github.com/gurinderu/craft/commit/76472684cb0321911bfb76ab23f614bf1f99d8c5))
* **memory:** deadnix and fmt findings need the same title to match a record; same-spot dedup keeps distinct tool findings apart ([#180](https://github.com/gurinderu/craft/issues/180)) ([638bb4e](https://github.com/gurinderu/craft/commit/638bb4eb53ef6034b201a523fd30c80f0d0fce03))

## [0.24.3](https://github.com/gurinderu/craft/compare/v0.24.2...v0.24.3) (2026-10-07)


### Bug Fixes

* **memory:** a newer passed record overrides a withdrawn or superseded store record ([#171](https://github.com/gurinderu/craft/issues/171)) ([a8bcfb1](https://github.com/gurinderu/craft/commit/a8bcfb122e400f90f88d468371f151833a4279fe))
* **memory:** match a reworded finding to its record by file, line and lens, with a judge for contested pairs ([#173](https://github.com/gurinderu/craft/issues/173)) ([a5f5d92](https://github.com/gurinderu/craft/commit/a5f5d925c318f7516aa2ab179697a073a0005fea))

## [0.24.2](https://github.com/gurinderu/craft/compare/v0.24.1...v0.24.2) (2026-10-07)


### Bug Fixes

* **memory:** merge store-id records with launcher copies; withdrawn records block passed copies ([#170](https://github.com/gurinderu/craft/issues/170)) ([512b443](https://github.com/gurinderu/craft/commit/512b443cfa88c35096d5d1f89efca30ebe12d35a))
* **review:** derive a missing record id by the memory skill's rule; addressing-findings writes dispositions to memory without asking ([#168](https://github.com/gurinderu/craft/issues/168)) ([7e32ef3](https://github.com/gurinderu/craft/commit/7e32ef3a04ed780f4e4ee9d3386ef969d3043c84))

## [0.24.1](https://github.com/gurinderu/craft/compare/v0.24.0...v0.24.1) (2026-10-07)


### Bug Fixes

* **review:** a passed priorDecisions adds to the engine's own recall, never replaces it ([#163](https://github.com/gurinderu/craft/issues/163)) ([26b5c5d](https://github.com/gurinderu/craft/commit/26b5c5d431b9968f5fc0ea5b0676b0889a738973))
* **review:** count new passed records after the one read; a malformed recalled record claims no id ([#166](https://github.com/gurinderu/craft/issues/166)) ([b25361e](https://github.com/gurinderu/craft/commit/b25361e6a126c3d46b2aecb8a405bd3564363b57))
* **review:** one prior-decision cap across recalled and passed records; nested reviews name both parts ([#165](https://github.com/gurinderu/craft/issues/165)) ([dca57ef](https://github.com/gurinderu/craft/commit/dca57ef524cd02ce802843e1e2400fcf34fccd06))
* **review:** the audit counts the launcher's accepted records; a well-formed recalled record holds its id whatever its status ([#167](https://github.com/gurinderu/craft/issues/167)) ([1901dc9](https://github.com/gurinderu/craft/commit/1901dc93e89c854be3ae35347e48947ac0664bd2))

## [0.24.0](https://github.com/gurinderu/craft/compare/v0.23.1...v0.24.0) (2026-10-07)


### Features

* **memory:** deferred findings become open questions; lessons offered from recurring findings ([#162](https://github.com/gurinderu/craft/issues/162)) ([7ba1452](https://github.com/gurinderu/craft/commit/7ba145249acbfe4d034c3ee71db9823aa4e2da0b))
* **review:** review engines recall remembered decisions themselves on any launch ([#158](https://github.com/gurinderu/craft/issues/158)) ([ec8f602](https://github.com/gurinderu/craft/commit/ec8f602178c806b0e4b61db2879e09b57d397935))

## [0.23.1](https://github.com/gurinderu/craft/compare/v0.23.0...v0.23.1) (2026-10-07)


### Bug Fixes

* **workflows:** keep every workflow script under the harness's 512 KiB limit ([#156](https://github.com/gurinderu/craft/issues/156)) ([ffaf2ec](https://github.com/gurinderu/craft/commit/ffaf2ecece47306c6aa230213a2e17d234122694))

## [0.23.0](https://github.com/gurinderu/craft/compare/v0.22.0...v0.23.0) (2026-10-07)


### Features

* **ci:** quality delta between a PR's base and head in the job summary ([#136](https://github.com/gurinderu/craft/issues/136)) ([fcdf184](https://github.com/gurinderu/craft/commit/fcdf184ceedec07641476f6ea502ade015964e39))
* **ci:** weekly Stryker mutation run over lib/ with a ratcheted floor ([#138](https://github.com/gurinderu/craft/issues/138)) ([286686a](https://github.com/gurinderu/craft/commit/286686afa27ba938ea917d2d50934b79871c107b))
* **gate:** every lib module at maximum type strictness; harden run-store readers ([#116](https://github.com/gurinderu/craft/issues/116)) ([2a5a418](https://github.com/gurinderu/craft/commit/2a5a41897905ba8e5c6224dc5da62ae233cb3785))
* **gate:** hold the inlined lib modules to maximum type strictness ([#115](https://github.com/gurinderu/craft/issues/115)) ([ac60751](https://github.com/gurinderu/craft/commit/ac60751a607b153d5e6caee8d2b4e3c1fe2c460f))
* **gate:** the engines read model output as unknown, pass closed agent options, and cannot reach the clock ([#122](https://github.com/gurinderu/craft/issues/122)) ([4ad720b](https://github.com/gurinderu/craft/commit/4ad720b1227a1d5720c8f4c49e40fd9250731560))
* **gate:** the engines' own code under maximum type strictness ([#119](https://github.com/gurinderu/craft/issues/119)) ([c2bf4f2](https://github.com/gurinderu/craft/commit/c2bf4f27112ee6ec376dcd7a78e9613993f4e3c6))
* **gate:** the OpenCode plugin's .mjs, tests included, under maximum type strictness ([#120](https://github.com/gurinderu/craft/issues/120)) ([0659840](https://github.com/gurinderu/craft/commit/0659840d4d900b449eae398eeb3f2e9a6ba5fbff))
* **gate:** the tests under maximum type strictness ([#118](https://github.com/gurinderu/craft/issues/118)) ([cb8db6f](https://github.com/gurinderu/craft/commit/cb8db6fabce2f8273ae7a1148b52d161d6fcb78b))
* **gate:** type-check lib/*.mjs with tsc --checkJs ([#113](https://github.com/gurinderu/craft/issues/113)) ([6632a8a](https://github.com/gurinderu/craft/commit/6632a8a1947bca926a972155d91b06018cc956ea))
* **gate:** typescript-eslint type-aware rules in lint and on the engines ([#126](https://github.com/gurinderu/craft/issues/126)) ([11e54e8](https://github.com/gurinderu/craft/commit/11e54e8ae31c2bf28708c804f7a47acb13142d82))
* **review:** a changed public contract path forces the compat lens on ([#152](https://github.com/gurinderu/craft/issues/152)) ([d4f5940](https://github.com/gurinderu/craft/commit/d4f5940889be8531687ccef085b237c76fed41f2))
* **review:** review remembers rejected findings — prior decisions from project memory, PR-thread rejections recorded ([#155](https://github.com/gurinderu/craft/issues/155)) ([62e6563](https://github.com/gurinderu/craft/commit/62e6563535aa17922f6e9518479e4e6033ec37fd))
* **skills:** addressing-findings fixes the property, falsifies per element, covers introduced bounds ([#145](https://github.com/gurinderu/craft/issues/145)) ([5033a80](https://github.com/gurinderu/craft/commit/5033a80f9e5dac9f68a067b492e338e5412cac49))
* **skills:** compatibility — language-agnostic backward-compatibility catalogue read by the compat lens ([#147](https://github.com/gurinderu/craft/issues/147)) ([edf8822](https://github.com/gurinderu/craft/commit/edf88222164f18335abdcabec7fcd138f8339636))
* **skills:** distributed-races — language-agnostic race catalogue read by the reconciler lens ([#144](https://github.com/gurinderu/craft/issues/144)) ([c22b3db](https://github.com/gurinderu/craft/commit/c22b3db14e12d521926b49702d83aa337f6fba76))
* **skills:** memory — abstract project memory for decisions, lessons and open questions ([#151](https://github.com/gurinderu/craft/issues/151)) ([48f8f33](https://github.com/gurinderu/craft/commit/48f8f33fee11e8e535355600111b74567d9b8ff8))


### Bug Fixes

* **audit:** say in the report and record when a craft agent was unavailable ([#111](https://github.com/gurinderu/craft/issues/111)) ([0885377](https://github.com/gurinderu/craft/commit/08853773c49edda29082f651dc364e60c51055a9))
* **audit:** treat a whitespace-only synthesis answer as no report ([#130](https://github.com/gurinderu/craft/issues/130)) ([0062f65](https://github.com/gurinderu/craft/commit/0062f656cc1ef2ef891d535a40657af26f561bce))
* **engines:** one record shape for an unavailable craft agent; audit carries the nested review's section ([#148](https://github.com/gurinderu/craft/issues/148)) ([2c013a5](https://github.com/gurinderu/craft/commit/2c013a5335d2aed9b607d6bb103ce5ec4df3ded0))
* **gate:** count any carried inside a type; refuse globalThis and host escapes in the engines ([#125](https://github.com/gurinderu/craft/issues/125)) ([dfb4b81](https://github.com/gurinderu/craft/commit/dfb4b81cba2d10c91e4bb5f6a38aa68232e1f4dc))
* **gate:** directives read from tsc's parse; tests for the gate tooling's survivors ([#140](https://github.com/gurinderu/craft/issues/140)) ([bed93c9](https://github.com/gurinderu/craft/commit/bed93c9a72629c0893c48199e4994c6c2b0bc4fd))
* **gate:** every launch names the plugin-prefixed id; check-workflows and check-skills refuse a bare one ([#150](https://github.com/gurinderu/craft/issues/150)) ([f5b429e](https://github.com/gurinderu/craft/commit/f5b429e0135d9afeb31454fa08942d964338a15c))
* **log-run:** a checkpoint file holding valid JSON that is not an object ([2a5a418](https://github.com/gurinderu/craft/commit/2a5a41897905ba8e5c6224dc5da62ae233cb3785))
* **logging:** the engine revision reaches the record without passing through model output ([#149](https://github.com/gurinderu/craft/issues/149)) ([3b173ef](https://github.com/gurinderu/craft/commit/3b173ef230f2bfa48c6d3918a720e8073e7585a6))
* post-merge review — no double count of nested fallbacks, one-line errors, fail-closed launch inventory, explicit agent keys ([#154](https://github.com/gurinderu/craft/issues/154)) ([55aae76](https://github.com/gurinderu/craft/commit/55aae764fb3c6df88b9618614b2846eaa323ae5d))
* **review:** decode git paths without TextEncoder/TextDecoder, which the Workflow sandbox lacks ([#121](https://github.com/gurinderu/craft/issues/121)) ([55c3e17](https://github.com/gurinderu/craft/commit/55c3e17a6eba3ecaf1f4ec80d4e3398891c1785f))
* **run-record:** one stored-record type and one cost rule for every reader ([#117](https://github.com/gurinderu/craft/issues/117)) ([6ab4820](https://github.com/gurinderu/craft/commit/6ab482091233299938f20c8ad3c5433b5a6f48be))

## [0.22.0](https://github.com/gurinderu/craft/compare/v0.21.0...v0.22.0) (2026-10-01)


### Features

* **analyze:** round-pair measurement of whether a re-review gets cheaper ([#108](https://github.com/gurinderu/craft/issues/108)) ([b7e9f82](https://github.com/gurinderu/craft/commit/b7e9f8255779773ba21f7896efcd7bdb0f403e95))


### Bug Fixes

* **analyze:** a round pair with no recorded input digests is not comparable ([#109](https://github.com/gurinderu/craft/issues/109)) ([870f39e](https://github.com/gurinderu/craft/commit/870f39e6ad587fe6f425735d9349ba59c7ac87fb))
* **review:** a gate-failed profile's surface drops are not savings; test the lensesRan merge end to end ([#100](https://github.com/gurinderu/craft/issues/100)) ([406fc72](https://github.com/gurinderu/craft/commit/406fc7216890e5b9af1da0211bf710ddeb820592))
* **review:** a red gate does not record its profile's unrequested optional lenses as skipped ([#102](https://github.com/gurinderu/craft/issues/102)) ([fcbf692](https://github.com/gurinderu/craft/commit/fcbf692f7e89b55b4e1a52bba0a237af2dbb7dcc))
* **review:** an unestablished fingerprint basis reports lost re-review memory instead of passing as a basis change ([#105](https://github.com/gurinderu/craft/issues/105)) ([e736fcc](https://github.com/gurinderu/craft/commit/e736fccbf414e8edd12a99b10c9b7d19ea3ce67c))
* **review:** checkpoints carry the run's engine revision, so a recovered round keeps a same-basis memory ([#106](https://github.com/gurinderu/craft/issues/106)) ([379b620](https://github.com/gurinderu/craft/commit/379b620526959ca904a725f0a3491d38aa1eeaac))
* **review:** lensesRan holds for a profile that lost a slice of every lens ([#103](https://github.com/gurinderu/craft/issues/103)) ([544b43e](https://github.com/gurinderu/craft/commit/544b43e7f5c9fe668bc00e1cbeaae0615bc7ac78))
* **review:** say in the report when the reviewer agent was unavailable, what it cost, and how to enable it ([#110](https://github.com/gurinderu/craft/issues/110)) ([1a9e1f4](https://github.com/gurinderu/craft/commit/1a9e1f45a8a7349b22305e088f7234ee1719b11f))
* **review:** the engine, which computes the fingerprints, decides their basis from raw revisions ([#107](https://github.com/gurinderu/craft/issues/107)) ([aac5eb7](https://github.com/gurinderu/craft/commit/aac5eb7fff6952a3a6ab9aae20ad98780844d072))
* **review:** the fingerprint basis is its own table, so a revision bump keeps re-review memory ([#104](https://github.com/gurinderu/craft/issues/104)) ([319a42c](https://github.com/gurinderu/craft/commit/319a42ccef1aa6387f46132fbab44be0a5fa52d3))

## [0.21.0](https://github.com/gurinderu/craft/compare/v0.20.0...v0.21.0) (2026-09-30)


### Features

* **review:** surface when re-review memory is off on a detached HEAD ([#96](https://github.com/gurinderu/craft/issues/96)) ([050cedb](https://github.com/gurinderu/craft/commit/050cedb9cdf467329a2b52efe2b5a624ddf9de9d))


### Bug Fixes

* **review:** a detached HEAD stops chaining review rounds ([#99](https://github.com/gurinderu/craft/issues/99)) ([4b2388f](https://github.com/gurinderu/craft/commit/4b2388feb888e5ef05cb5b64814f86897a97cefa))
* **review:** cap a re-found finding's transport why by length, not by whyRef ([#97](https://github.com/gurinderu/craft/issues/97)) ([a8017f1](https://github.com/gurinderu/craft/commit/a8017f15edf8083d64e20488ddad4144e28fed2f))
* **review:** surface-gate share keeps a passing profile's saving on a mixed gate-fail run ([#94](https://github.com/gurinderu/craft/issues/94)) ([1df9f95](https://github.com/gurinderu/craft/commit/1df9f95854e7f26e126fd7cf8f6c4677faf6e004))
* **review:** the verdict names its cause — INCOMPLETE (not-run) vs PARTIAL COVERAGE ([#98](https://github.com/gurinderu/craft/issues/98)) ([24c7b75](https://github.com/gurinderu/craft/commit/24c7b7514aaee00dd099fbd2b26ae20f6ac35d7a))

## [0.20.0](https://github.com/gurinderu/craft/compare/v0.19.0...v0.20.0) (2026-09-25)


### Features

* **analyze:** report surface-gate savings from the run record ([#91](https://github.com/gurinderu/craft/issues/91)) ([ec6e396](https://github.com/gurinderu/craft/commit/ec6e396ce8c1db0a602a7e3e3b277119362a4954))
* **review,analyze:** record dispatched gate lenses and report the surface-gate share ([#92](https://github.com/gurinderu/craft/issues/92)) ([2ca2eba](https://github.com/gurinderu/craft/commit/2ca2ebae32c69a5e42ecdeee1aa84368844d671e))
* **review:** carry a short why in the prior-round transport, full why by reference ([#93](https://github.com/gurinderu/craft/issues/93)) ([331cc3e](https://github.com/gurinderu/craft/commit/331cc3ed1f61f4e9de26ded903142f8a0458ac52))
* **review:** gate expensive whole-repo lenses on diff surface (fail-open) ([#89](https://github.com/gurinderu/craft/issues/89)) ([2939715](https://github.com/gurinderu/craft/commit/2939715d5e06e0cabaa0d983c2808b4fac548e44))

## [0.19.0](https://github.com/gurinderu/craft/compare/v0.18.1...v0.19.0) (2026-09-23)


### Features

* add delivery-parity gate for review agent ports ([fac2dd8](https://github.com/gurinderu/craft/commit/fac2dd8a3454db0f0f6a555f8f6675251808b555))
* gate that the two deliveries of a review agent report the same outcomes ([cdf2961](https://github.com/gurinderu/craft/commit/cdf2961a3158a410ba43c3fab3b89c3877a9eca4))
* link stalled-run recovery to the harness session id, not the project path ([731c16b](https://github.com/gurinderu/craft/commit/731c16bd4df7b45950ad42dc5c63e1afdc3e3308))
* **observability:** record real run cost from per-agent transcripts ([#86](https://github.com/gurinderu/craft/issues/86)) ([915132f](https://github.com/gurinderu/craft/commit/915132f7358162a00fa2c13168d4450d0a46db75))
* **parity:** compare deliveries by registered requirement groups, not the outcome set alone ([#80](https://github.com/gurinderu/craft/issues/80)) ([b45e80f](https://github.com/gurinderu/craft/commit/b45e80f7026bc2ec7d783a46d5bc85b143967801))
* rebuild a stalled run's ledger from the harness journal ([d913c32](https://github.com/gurinderu/craft/commit/d913c32ad2ee64c1f956df904e9935944e0ed43b))
* rebuild a stalled run's ledger from the harness journal ([f84c4d2](https://github.com/gurinderu/craft/commit/f84c4d297f395ebf50527db83efed218c7aed23a))
* **review:** a failure-windows lens, enforced by the planner ([a94d6a3](https://github.com/gurinderu/craft/commit/a94d6a3c24e34095d09e3582973760242d3ea977))
* **review:** ownership retires, three lenses move to an optional pass ([#70](https://github.com/gurinderu/craft/issues/70)) ([9af6e5f](https://github.com/gurinderu/craft/commit/9af6e5f879fd6be6bc6b5e1b7cb0682269298e27))
* **review:** re-anchor the finding fingerprint on symbol+ruleId and flag regressions ([#84](https://github.com/gurinderu/craft/issues/84)) ([41b6f5a](https://github.com/gurinderu/craft/commit/41b6f5a8043eb79557e4c1e94f4fa3e8e17e226d))
* **review:** require positive work-evidence and demote an unsupported green to INCOMPLETE ([#82](https://github.com/gurinderu/craft/issues/82)) ([49fedec](https://github.com/gurinderu/craft/commit/49fedec58f2bc7ea46b334ed1c684b83fc44b2fb))


### Bug Fixes

* a dimension table does not overrule the verdict line above it ([2ca67ed](https://github.com/gurinderu/craft/commit/2ca67edc67337ce2c73a6c88099750d76c9ea69c))
* a marker the prompt spells out is a marker the refusal can echo ([90474ae](https://github.com/gurinderu/craft/commit/90474aeb7cc754adbdedaa7a9aa4beb6a44e7ab8))
* a pronoun is not what separates a refusal from a finding ([79a03b6](https://github.com/gurinderu/craft/commit/79a03b6cb4d824b8584d2646fea46c590bed0469))
* a refusal is a refusal however it signs off ([87cfa1a](https://github.com/gurinderu/craft/commit/87cfa1a9901a906539adb1ed27b65225d98a455e))
* a tab is four columns, and the tail arm needed its own falsifier ([1daf3d5](https://github.com/gurinderu/craft/commit/1daf3d5272b92bcfbaff958be5e6fa92fcfa24e8))
* a table can plausibly be an instruction quotation ([9ddd137](https://github.com/gurinderu/craft/commit/9ddd137b49b4ca0d90dedf09cef9a2f5dabd9202))
* a table is not a quotation, and a finding is not a refusal ([8d39042](https://github.com/gurinderu/craft/commit/8d390429e926dbab3054084af69d1577c049d02a))
* an Approve must stay reachable ([fa1f3fb](https://github.com/gurinderu/craft/commit/fa1f3fb74db35e1ab9cfa7ee1dde84ae53258639))
* an opencode session that did not answer is never an approval ([c66b4a8](https://github.com/gurinderu/craft/commit/c66b4a8f90c422df627908d030c050744604c992))
* an unconsolidated audit is partial at every severity, not only when clean ([162fec0](https://github.com/gurinderu/craft/commit/162fec0b2eead4d46a9e432c8356c4d0fd9279c3))
* **analyze-runs:** record token field is a run pool, not output — split by run type ([#85](https://github.com/gurinderu/craft/issues/85)) ([f27a01d](https://github.com/gurinderu/craft/commit/f27a01daf6c1c33536572cd763e143dc2b348b96))
* anchor the one anchored arm to a line, and freeze the vocabulary ([3ce8e26](https://github.com/gurinderu/craft/commit/3ce8e26d72af6d811cb5b9020805bd0780458ee3))
* ask the parser, not one of its arms — and let no marker be echoed ([a0d1a4b](https://github.com/gurinderu/craft/commit/a0d1a4b944e4ec44bea33ca1a9d89ff0c2499e55))
* both wholesale answers to the keyword arm were wrong ([c1b5555](https://github.com/gurinderu/craft/commit/c1b5555b59849ed6c20a168831c99150030185da))
* cannot is one word ([7d9cbbc](https://github.com/gurinderu/craft/commit/7d9cbbcf5223a81d16985cc257e24a41cd42a1a8))
* carry verify verdicts into the journal-reconstructed ledger ([f0fa5ca](https://github.com/gurinderu/craft/commit/f0fa5ca511dbb3eb4fe3c56c6870f1da2dc09e1e))
* dedup journal-reconstructed findings and stop trusting broken verify links ([f8e498e](https://github.com/gurinderu/craft/commit/f8e498e464e32994679a7d530b86a8bfdaa17c76))
* derive repoKey correctly across git versions and topologies, surface why journal recovery refused ([280eb96](https://github.com/gurinderu/craft/commit/280eb96486bdb49044cf29961b853b3b66a57d55))
* drop the fallback journal-match birthtime window, which no real run could pass ([68dc5ba](https://github.com/gurinderu/craft/commit/68dc5badd491f8b2ce402c15fa4a06cfacf88293))
* **engines:** the repo refusal is advertised and recorded, and a crate path cannot escape the repo ([a1359da](https://github.com/gurinderu/craft/commit/a1359da98daca02ce4433ab25972cfb84f017a6f))
* every row shape must reach stage two ([f2fdb16](https://github.com/gurinderu/craft/commit/f2fdb16e850f4e855a3e9c548f5b5144056fc909))
* force a full re-scan when the prior round came from a journal ([57aba02](https://github.com/gurinderu/craft/commit/57aba02fed13f7d026e8e04c8c9c8a3fb14212bb))
* key repoKey to the shared .git, not a worktree's own toplevel ([dc39d6b](https://github.com/gurinderu/craft/commit/dc39d6ba529187eabf34e3688bf6770bbe48bf6b))
* measure the agent body, not the whole file, and close three vacuous checks in delivery-parity ([98f6d1d](https://github.com/gurinderu/craft/commit/98f6d1ddea868ea8ed4c09f762ab89b878e07ba4))
* name the limit that actually bound the attempt, and why it failed ([c56d0e7](https://github.com/gurinderu/craft/commit/c56d0e70ae5c3c61997de3cf3f877334d729cee9))
* normalise the apostrophe instead of spelling every contraction twice ([64ef662](https://github.com/gurinderu/craft/commit/64ef662ac3ec41abc0ec4587dea4d5de3333027e))
* normalise the text, anchor the permission arms, narrow the verbs ([22859c4](https://github.com/gurinderu/craft/commit/22859c4c20cbb5c5c81462f9e5ae3929810bb5fe))
* **observability:** a lost run record no longer costs the round chain ([#71](https://github.com/gurinderu/craft/issues/71)) ([e27f067](https://github.com/gurinderu/craft/commit/e27f06730992a927bab53ec266cf793ccb5b2c3e))
* **observability:** a run directory is proved before it is folded and deleted ([8aaea4e](https://github.com/gurinderu/craft/commit/8aaea4e27b25593c69a42cf96beac2fc172a5c18))
* **observability:** a run is filed under the identity it reviewed, not the one checked out at the end ([93f3f0f](https://github.com/gurinderu/craft/commit/93f3f0f8e5ba53b800faa969f4ddb6bc9ea1f8e8))
* **observability:** stop repairIndex leaking its temp file on a failed rename ([#88](https://github.com/gurinderu/craft/issues/88)) ([892dc44](https://github.com/gurinderu/craft/commit/892dc44e1b092c90aa4c05e68138910ab9b3af9f))
* **observability:** surface craftVersion→engine collisions in the run analyzer ([#87](https://github.com/gurinderu/craft/issues/87)) ([387d82d](https://github.com/gurinderu/craft/commit/387d82d5cedf0e774145f108210668ca06cd5301))
* **observability:** the refute denominator names its basis at both levels, and claims none over zero rows ([6e9c742](https://github.com/gurinderu/craft/commit/6e9c742252453c9e102180f446278120102fcdf4))
* **observability:** the rejoin flag reaches the CLI, so the ownership modes are real ([17f8361](https://github.com/gurinderu/craft/commit/17f83610c13cf23b64da9a7d8541ce4fb7fe29b0))
* **observability:** the rejoin path refuses where it used to guess, and is armed by what it claims ([0cb1103](https://github.com/gurinderu/craft/commit/0cb11039bc0463e4ba6d4df30d3a57ee77c2486d))
* **observability:** the run reads its own branch and head instead of asking the model ([f4b406b](https://github.com/gurinderu/craft/commit/f4b406bb73fee0dcee83ca3ce694748ad643cb95))
* **observability:** the run-directory ownership proof stands on computed git identity ([9542ebf](https://github.com/gurinderu/craft/commit/9542ebf824631bdf6efc4cefe424e6c1f48fde4d))
* **observability:** the run's identity is read off the working copy, and `head` stops deciding ownership ([ad01e35](https://github.com/gurinderu/craft/commit/ad01e35e265be3cda53a8460ec50065194c42bc0))
* **observability:** the unverified tier is read, and the refute denominator says which one it is ([5483762](https://github.com/gurinderu/craft/commit/54837627d88ff3294c01eae449092ccb97274e78))
* **opencode:** a fence needs a partner, a predicate needs a marker the prompt does not supply ([4386722](https://github.com/gurinderu/craft/commit/43867226755b451a3100b89aedb4f40e954f3fbf))
* **opencode:** one source for what an answer looks like, and a bounded retry ([03c34e1](https://github.com/gurinderu/craft/commit/03c34e1e7137e070a23475a7acd0d861fae27294))
* **opencode:** silence was reading as approval, and the deadline fired on every real repo ([2230296](https://github.com/gurinderu/craft/commit/2230296b38f0dbe25f302a6626007a23a9cb2a9c))
* **opencode:** the synthesis was the one path exempt from the rule, and prose still saturated the cap ([ae26571](https://github.com/gurinderu/craft/commit/ae26571295eb48e78a4dee5d58a75459365a8d59))
* protect checkpoint identity from payload override and session churn ([a2fbffd](https://github.com/gurinderu/craft/commit/a2fbffd6bf14e56deb96e3d9610f19dcb2b48960))
* raw text for the evidence, flattened text only for the refusal ([9cacd35](https://github.com/gurinderu/craft/commit/9cacd35bc4ecc85679906a57ba6935b2cfb901c5))
* recover a resumed run's journal by trying every session id it saw ([a97c21b](https://github.com/gurinderu/craft/commit/a97c21b89a62b823a972e0277d7663a0d3e708c2))
* require a positive branch tie before matching a journal by uniqueness ([1bd0de8](https://github.com/gurinderu/craft/commit/1bd0de8fe7e55468f366bcb34e8dc84adbe201a5))
* restore the indent skip — it was not dead defence ([7c5d1d0](https://github.com/gurinderu/craft/commit/7c5d1d0bbf2b87dc2f995cba55e92665d19658af))
* **review:** a death on the verification path may neither delete a finding nor gate a verdict ([dd61e84](https://github.com/gurinderu/craft/commit/dd61e842191629201e2286cd67449049ffb9d492))
* **review:** a half-dead panel says so, and an unchecked site stops gaining a row per round ([#72](https://github.com/gurinderu/craft/issues/72)) ([5ca82ce](https://github.com/gurinderu/craft/commit/5ca82ce6614915b139ba2849fbf3fd7737c0d533))
* **review:** a nested child of a fan-out does not enter the round chain ([6ca9495](https://github.com/gurinderu/craft/commit/6ca94950ac0985557a6eea6d8dc92c18be35a00c))
* **review:** a repeated preflight probe is declared and audited, not merely discouraged ([#69](https://github.com/gurinderu/craft/issues/69)) ([261ea51](https://github.com/gurinderu/craft/commit/261ea51ca6598c31c945d9eab19490c853535a97))
* **review:** distinguish a dead audit dimension from a skipped one in the run log ([#81](https://github.com/gurinderu/craft/issues/81)) ([4da66e6](https://github.com/gurinderu/craft/commit/4da66e6907e9e2dcf8a801ee7fd582fb0c03d934))
* **review:** every death on the verification path routes to unverified ([9902f9c](https://github.com/gurinderu/craft/commit/9902f9cfe8710faf79d4fa980328335208024379))
* **review:** qualify nested workflow launches with the plugin prefix, falling back to the bare name ([#79](https://github.com/gurinderu/craft/issues/79)) ([ce920fa](https://github.com/gurinderu/craft/commit/ce920fa4e7bcd77a1864cfa462f34806730b89c8))
* **review:** refuse to guess what an absolute `path` meant, instead of guessing wrong ([ae6839b](https://github.com/gurinderu/craft/commit/ae6839bae2ec367e71ca43245055c57eb225f1c5))
* **review:** stop reporting mis-aimed, unattributed and unchecked runs as clean ([cc2b492](https://github.com/gurinderu/craft/commit/cc2b492d0a573a217e0aca3b25c43e31eb3ae5b4))
* **review:** the argument that prevents reviewing the wrong repo now reaches the caller ([6568a43](https://github.com/gurinderu/craft/commit/6568a434d60763e046fdb85c9ce2e9a20d6f5854))
* **review:** the deadline budget stops reaching for a clock the sandbox forbids ([#76](https://github.com/gurinderu/craft/issues/76)) ([b21a2c0](https://github.com/gurinderu/craft/commit/b21a2c0b480350f66685d2e46c9fe015df202185))
* **review:** the failure-windows lens is bought by its signal, and notRun stops carrying run paths ([0cff288](https://github.com/gurinderu/craft/commit/0cff28881a17136f0bb8751180ab71e62887fda3))
* **review:** the three engines that cannot honour `repo` now refuse it, and quote `path` ([930e302](https://github.com/gurinderu/craft/commit/930e302fb10f10d2e0314366e5d49ff985fe86ca))
* **review:** unchecked Low/Info get their own tier instead of passing as Suspected ([73caa20](https://github.com/gurinderu/craft/commit/73caa20fcd78505b764cb37219beca088c80a4da))
* **rust-audit:** a crate path reaches the nested review repo-relative ([1c8e8f7](https://github.com/gurinderu/craft/commit/1c8e8f7b04f9eb31478a73929f52359d8778c331))
* stop asking which markdown shape is a quotation ([8bafd0d](https://github.com/gurinderu/craft/commit/8bafd0d2682fd6d8f393222be0677e5ad70fbc04))
* the boundaries the last round's gates introduced ([85f9868](https://github.com/gurinderu/craft/commit/85f9868515abeb71166c11b06fc735a45c1672e9))
* the cell's end anchor needed the newline its start anchor already had ([d684a0e](https://github.com/gurinderu/craft/commit/d684a0eb27fd372941d780e22b7115120f027aa2))
* the permission arm was anchored by a delimiter that could not occur ([d9bf2c6](https://github.com/gurinderu/craft/commit/d9bf2c62f4fc3d2596ae62843f4b8166983b064d))
* the refusal test was rejecting what the prompts mandate ([82e1989](https://github.com/gurinderu/craft/commit/82e1989695df4aba9d9dab6beee76525cbc3f359))
* the verdict marker joins the rule the other two already carry ([5fb2d76](https://github.com/gurinderu/craft/commit/5fb2d76875163a01c47db3e125f9d75485e08bbf))
* two false not-runs on the plan path ([c346cdf](https://github.com/gurinderu/craft/commit/c346cdf43c9b40fa7cd3a8a129614b91af787249))
* up to three spaces then a tab is an indented block too ([637b496](https://github.com/gurinderu/craft/commit/637b496423078a20e6ea96284fbd63665f92a23b))
* validate session id before it enters a filesystem path ([602e940](https://github.com/gurinderu/craft/commit/602e9400c72c5c95ce3bddded64444799bc23e19))
* wire the one surface that had no falsifier behind it ([e852d76](https://github.com/gurinderu/craft/commit/e852d7673bb34e900a4aa54c695ca7d845794642))


### Performance Improvements

* **review:** a lens reviews its slice of the diff, not all of it ([#77](https://github.com/gurinderu/craft/issues/77)) ([bde0109](https://github.com/gurinderu/craft/commit/bde01098c68264b1c96085a90a3112d9f1fa9bfc))
* **review:** a lens stops re-reading the whole finding pool on every tick ([#73](https://github.com/gurinderu/craft/issues/73)) ([4faa0ef](https://github.com/gurinderu/craft/commit/4faa0ef6f79f45c48c24a45efe4941a5fe09b240))
* **review:** an outage stops buying a second retry ladder per dead verifier ([#74](https://github.com/gurinderu/craft/issues/74)) ([29318fa](https://github.com/gurinderu/craft/commit/29318fa62a0151f5ab90742a9515942bf33cc88d))
* **review:** verification stops buying what cannot change the verdict ([#75](https://github.com/gurinderu/craft/issues/75)) ([f7eec12](https://github.com/gurinderu/craft/commit/f7eec124894793b9050164020ff191cf8ee20d48))

## [0.18.1](https://github.com/gurinderu/craft/compare/v0.18.0...v0.18.1) (2026-09-04)


### Bug Fixes

* a bound that fails open is not a bound ([5b00ca5](https://github.com/gurinderu/craft/commit/5b00ca58ff65df21ab80a5f484795db1d0df4e2d))
* absolute is not enough — refuse a logger that resolves inside the reviewed repo ([f6e6724](https://github.com/gurinderu/craft/commit/f6e6724d1c49b344e9c84b596767e9bfd2ad4234))
* let the engine find its own installed logger instead of filing nothing ([e74d4a7](https://github.com/gurinderu/craft/commit/e74d4a7b77ad7859906264e529bea989f5c9856b))
* let the engine find its own installed logger instead of filing nothing ([3ab0ce3](https://github.com/gurinderu/craft/commit/3ab0ce3374801a23cb695ada88259883ce98a0a0))
* one containment predicate, one table of cases, both implementations ([3909d19](https://github.com/gurinderu/craft/commit/3909d19a6ce6ec782e5a321d38cf1c00e71fa214))
* one guarded pipeline for every way the logger can be named ([00962ff](https://github.com/gurinderu/craft/commit/00962ff5fffe1c160fbbfe3fcd62c0dab3873d61))
* pin the search to one version, and give the third logger command its version too ([c5addb8](https://github.com/gurinderu/craft/commit/c5addb891fbe383957fcd2be4c4d27484bc8e9d8))
* read the options the invocation line actually advertises ([bd19b3a](https://github.com/gurinderu/craft/commit/bd19b3a15485e2b8b5b18526c313e189b3d8e510))
* refuse a relative config dir, and derive the checkpoint version from its payload ([5a4a9f8](https://github.com/gurinderu/craft/commit/5a4a9f8cd2f0ca18d11f928a7fea80f8d43d5108))
* **test:** make the agreement absolute, and bind the three engine rosters ([2082da9](https://github.com/gurinderu/craft/commit/2082da997848c5146f3149b6986e884af99f9bda))
* **test:** restore the mixed-case coverage, and make three stubs honest ([bb77317](https://github.com/gurinderu/craft/commit/bb77317115685eff4044b8d89d7d2dbdeee685fd))
* the absoluteness guard had no test, and the root repo inverted the predicate ([d2f5232](https://github.com/gurinderu/craft/commit/d2f523295df73e77197df51c5782f92e9bf5f528))
* the guard added last round had no test, and the resolver swallowed every error ([c539ce8](https://github.com/gurinderu/craft/commit/c539ce8b5d04b32934ad5967afc87521c86fc196))
* the option must LAND, not merely parse ([64dcbc1](https://github.com/gurinderu/craft/commit/64dcbc109e0ffb58fbef9abf673b067bb3ee9397))
* the two thin pins take the same args, and a key must not reach through the prototype ([e7b1750](https://github.com/gurinderu/craft/commit/e7b17503813030500b9e086d24dc17fddad1a65a))

## [0.18.0](https://github.com/gurinderu/craft/compare/v0.17.0...v0.18.0) (2026-09-03)


### Features

* **review:** the intent lens attacks claims made inside the diff ([deaa17e](https://github.com/gurinderu/craft/commit/deaa17e8fc983532039b7176da840aa1c9b210c1))
* **review:** the intent lens attacks claims made inside the diff, not only the PR text ([765bb80](https://github.com/gurinderu/craft/commit/765bb80089371dea2ab45f0ac49a52606d7d2f17))


### Bug Fixes

* a checkpoint rejoin must prove the run's identity ([bfe78f2](https://github.com/gurinderu/craft/commit/bfe78f263f34ab32d2c4a39dd3f3e150f4279363))
* a directory nobody could read must not be deleted for it ([d985c3d](https://github.com/gurinderu/craft/commit/d985c3d9d38ffb6f8a40e542ae9c5c518347cd5b))
* **adversarial-review:** a panel that lost a member decides nothing ([cf7a296](https://github.com/gurinderu/craft/commit/cf7a2963ee322653faedf36b2b40fe359be23c18))
* **adversarial-review:** a verdict nobody cast must not decide a finding ([af54db0](https://github.com/gurinderu/craft/commit/af54db03568c7901641a33aa34f6fcedc2296b08))
* **adversarial-review:** ask the same question of the premise axis ([215a7e4](https://github.com/gurinderu/craft/commit/215a7e441b4911a14bff8c00220ec3d55b247cf9))
* **adversarial-review:** ask what the absent vote could have changed ([0821fad](https://github.com/gurinderu/craft/commit/0821fada44402fa3ea0381a281be0f565f16fb8e))
* **adversarial-review:** gate on what the absent vote could have decided, and read no vote we cannot parse ([ddfd2d6](https://github.com/gurinderu/craft/commit/ddfd2d67d687891aa7470fac353934e7b512eeb9))
* **adversarial-review:** the severity axis is the third one silence decided ([66c579e](https://github.com/gurinderu/craft/commit/66c579e1d58018569d5d8c20df870babfd90d2f8))
* **adversarial-review:** unjudged coverage-gap checks reach notRun ([bf97c6a](https://github.com/gurinderu/craft/commit/bf97c6a467e65ba71fe041d4f6bcb6e6796da3b4))
* **adversarial-review:** unjudged coverage-gap checks reach notRun ([8fa6d7c](https://github.com/gurinderu/craft/commit/8fa6d7c9259f3021835b121763ab16a135099a05))
* an unbounded retry, two ungated properties, and a gotcha that named the wrong file ([8fcadeb](https://github.com/gurinderu/craft/commit/8fcadeb28ac32c345e3a45ae8c65cd25cd66dfb7))
* keep one run's checkpoints in one directory when the first one failed ([42abf61](https://github.com/gurinderu/craft/commit/42abf61642f968d48dce6373e17b840d89926deb))
* land the gotcha correction for real, and stop pinning a race with a coin flip ([4d1d9ca](https://github.com/gurinderu/craft/commit/4d1d9cabee6e3f6f9d74b62cf709f62ac4209d04))
* make the checkpoint rejoin opt-in, so concurrent runs cannot merge ([1d1a338](https://github.com/gurinderu/craft/commit/1d1a33813301aecea54645420cd05aaf620ff18b))
* refuse a model-supplied --dir outside the store, and stop attributing a record to a repo nobody reviewed ([226adc4](https://github.com/gurinderu/craft/commit/226adc49f903a64a05fc90e8090aec770f1fc422))
* rejoin one run's checkpoints when the first one failed ([9ae6377](https://github.com/gurinderu/craft/commit/9ae6377c0a99e97f0040b18573fb9b12a269c556))
* **review:** close the six findings from the cold review of this branch ([bbaff06](https://github.com/gurinderu/craft/commit/bbaff06de2f93959700ba9a9942ae21a3a60f3f9))
* **review:** report a lost run record instead of losing it silently ([10fc985](https://github.com/gurinderu/craft/commit/10fc98560a354faa822d335fda32941389cdcd20))
* **review:** report a lost run record instead of losing it silently ([d3c9e5c](https://github.com/gurinderu/craft/commit/d3c9e5cb3151cd4d797a3032725cef0a79553238))
* **review:** restage the regenerated inline region ([a7087ec](https://github.com/gurinderu/craft/commit/a7087ec938bc8d40c0b4c2f887707e15cccbbfae))
* **review:** separate the two halves of the intent brief ([13388c2](https://github.com/gurinderu/craft/commit/13388c280a50b85643c5c5963d21a829dbb967a8))
* **review:** the inlined judge called a helper the fence never carried ([e1ee42e](https://github.com/gurinderu/craft/commit/e1ee42eb62003d7249e6cc787b40abe4a3b1a1f2))
* **review:** the prior-round read is telemetry too, and the marker leads the report ([a89b843](https://github.com/gurinderu/craft/commit/a89b843a3ad77288a6347bb17e3259c1ef4b9ee2))
* round three — the loud failure leaked the record, and the copy drifted again ([6041eaa](https://github.com/gurinderu/craft/commit/6041eaa62d7c2e238f8c3a5db16d212c7826593b))
* **telemetry:** a checkpoint rejoin must prove the run's identity ([845fcdd](https://github.com/gurinderu/craft/commit/845fcdd6ef2dd176eaa8fc5c74e30ea67ede4fa1))
* the correction was itself wrong, and the banner fix reached one engine of four ([5887094](https://github.com/gurinderu/craft/commit/5887094bc7eae265696e2de82969f8f84aff1a86))
* the guard must cost the directory, never the record — and three runs must not share one ([022d0bb](https://github.com/gurinderu/craft/commit/022d0bbd14f42625322c0f9022d770be03142995))
* the name must be claimed, not probed — and a minted directory must be said out loud ([e6dd39a](https://github.com/gurinderu/craft/commit/e6dd39af3910c2208cdb64fcfeb757912becb97a))
* the rejoin's identity was empty on every path that could arm it ([b8def1f](https://github.com/gurinderu/craft/commit/b8def1f7caa73c42af22842b2f60c58dac8a4939))
* **workflows:** stage each run record through its own temp file ([41dfb0b](https://github.com/gurinderu/craft/commit/41dfb0b4ee550aaa56c033b47e75ccbeb89aa55f))

## [0.17.0](https://github.com/gurinderu/craft/compare/v0.16.0...v0.17.0) (2026-09-02)


### Features

* **opencode:** mandate a terminal VERDICT line from a closed vocabulary ([0f45a12](https://github.com/gurinderu/craft/commit/0f45a127263cfd5a19692a855b48d7917db259ef))
* **telemetry:** give a run record an engine revision the version cannot supply ([164dc4f](https://github.com/gurinderu/craft/commit/164dc4fd8e09541768e1baa53b9e7c2c6a3c2476))
* **telemetry:** stamp every record with its engine, and offer a backfill ([a683b13](https://github.com/gurinderu/craft/commit/a683b139b83c43e9fe0a333da0fe919bc7d9332e))
* **telemetry:** tell two engines apart when the version cannot ([1c58477](https://github.com/gurinderu/craft/commit/1c58477f0107fd9406210fa88ab5cb59b66e1df2))


### Bug Fixes

* a tool that could not run is not a clean verdict ([67ad8f7](https://github.com/gurinderu/craft/commit/67ad8f77db4b86a2416199c4547fe1ad61e562a7))
* **adversarial-review:** a run where the work died must not report a clean approval ([931681b](https://github.com/gurinderu/craft/commit/931681b3d4dfcffc56152738a3b5ed299a575aff))
* **adversarial-review:** a scout with no file list is an unknown diff, not an empty one ([5446ece](https://github.com/gurinderu/craft/commit/5446ece63f587da8ba3d49e895afdedf86d98434))
* **adversarial-review:** do not grant a green on the scout's word alone ([e9f1709](https://github.com/gurinderu/craft/commit/e9f17098fae72af96372f484843079cbb67717f7))
* **adversarial-review:** don't call zero lenses 'every lens died' ([e17dc44](https://github.com/gurinderu/craft/commit/e17dc44b87dbc9d55f55d3e1ba15937cab83602c))
* **adversarial-review:** resolve the cross-check base independently, and block on unverified coverage gaps ([a628238](https://github.com/gurinderu/craft/commit/a628238b8c86673a637d83c61e7ace75b760de90))
* **adversarial-review:** stop granting a green on the scout's word ([c1e9a52](https://github.com/gurinderu/craft/commit/c1e9a5280d3f72de7173e71790ba46e9ade88717))
* **agents:** architecture reviewer reports INCOMPLETE when no graph could be built ([96f8e30](https://github.com/gurinderu/craft/commit/96f8e30fbb3852cfef7538db4a1a0650237345db))
* **analyze-runs:** make the verdict buckets actually exclusive ([6e6dd6e](https://github.com/gurinderu/craft/commit/6e6dd6e123cf00fe30a992040d2304d95ed0d9a7))
* **analyze-runs:** rank uncovered FILES, and keep notRun about fragility ([c69b19e](https://github.com/gurinderu/craft/commit/c69b19e8bd414effdbf0bea3b2317dce3953fbfa))
* **analyze-runs:** say when an aggregate spans engines it cannot separate ([52fa42e](https://github.com/gurinderu/craft/commit/52fa42e8254b56cece29b96bff038010a385cf94))
* **analyze-runs:** stop crying ENGINE BOUNDARY over one engine ([0c5a8dc](https://github.com/gurinderu/craft/commit/0c5a8dc757045137aca16088ca1b081a9be86bec))
* **audit:** a tool that never ran is not a clean tool ([bea7102](https://github.com/gurinderu/craft/commit/bea710265c171fba2ac7c48880c92cdde2cbd616))
* **audit:** a tool that never ran is not clean ([e222096](https://github.com/gurinderu/craft/commit/e2220968b50335882266fedbe6cf51d143020944))
* **checkers:** an empty scan directory fails instead of reporting all clean ([9c01eff](https://github.com/gurinderu/craft/commit/9c01eff66a99bab100309d7057a6a12309655f7d))
* **ci:** fail when a record-filing workflow carries no CRAFT_VERSION stamp ([7a3f318](https://github.com/gurinderu/craft/commit/7a3f318dce410d5a5583a9feb06a9522a84f2816))
* **craft-log-run:** say when index.jsonl lines could not be read ([868b173](https://github.com/gurinderu/craft/commit/868b1734e1b6cd455832ed7f875e7d1503537890))
* **hooks:** close the Bash hole in the memory guard, make freshness arrive in time ([5798ecd](https://github.com/gurinderu/craft/commit/5798ecd7e4f20f07413a18415cff9a27c3ce946d))
* **opencode:** a dimension that never ran is not an Approve ([8c943c5](https://github.com/gurinderu/craft/commit/8c943c579a8cea2d2516de326b1a7da34aa223ee))
* **opencode:** a dimension that never ran is not an Approve ([daec22b](https://github.com/gurinderu/craft/commit/daec22bbc9cdb59a5a71ee8b7ecff3e9d35aa863))
* **opencode:** a gate that could not run makes rust-reviewer INCOMPLETE, not Approve ([b54ccee](https://github.com/gurinderu/craft/commit/b54ccee0ddfe279643f413338a0a2eb0ac15b4c1))
* **opencode:** an architecture audit with no graph is not Healthy ([c0cf751](https://github.com/gurinderu/craft/commit/c0cf751b0734acf7bea71cc0cfe19e768254cabc))
* **opencode:** an unanticipated INCOMPLETE must not fall through to Approve ([e283b4d](https://github.com/gurinderu/craft/commit/e283b4d41827dc3726756d5743f28f29fa35fc6f))
* **opencode:** anchor the INCOMPLETE test to the verdict phrase ([b538bd0](https://github.com/gurinderu/craft/commit/b538bd0b0bd9cce212c449a5802cf6d8596c3647))
* **opencode:** finish the port — the agents never learned INCOMPLETE ([9f4461d](https://github.com/gurinderu/craft/commit/9f4461d1cbd10c37c4007bc3e2dcaa54f63c6823))
* **opencode:** one label for a dimension that checked nothing ([9fe8aff](https://github.com/gurinderu/craft/commit/9fe8aff5652e29d3fbc50040a4140031285b3f99))
* **opencode:** only the mandated uppercase VERDICT line is authoritative ([f2f29b1](https://github.com/gurinderu/craft/commit/f2f29b19a25a734c599c3695720a9bee74d20f1f))
* **opencode:** read the verdict from a structured line, not from prose ([d02006e](https://github.com/gurinderu/craft/commit/d02006e261b743742da4540c62a479378b3ceff7))
* **opencode:** read the verdict from the structured line, not from prose ([ad46bb0](https://github.com/gurinderu/craft/commit/ad46bb007f7d746d9ab6332f7ebbce73f473ac4b))
* **opencode:** teach the opencode agents the INCOMPLETE (not run) verdict ([f1ed2a4](https://github.com/gurinderu/craft/commit/f1ed2a4927c6308e3a5e5b37ed2ef168a3caa79f))
* **opencode:** the prescribed INCOMPLETE wording without its parentheses is still INCOMPLETE ([06a166c](https://github.com/gurinderu/craft/commit/06a166c9edaecc0e714e4ecac2f64bc65cd78231))
* **opencode:** the rust-reviewer output template no longer plants a literal verdict ([5d08e4d](https://github.com/gurinderu/craft/commit/5d08e4d7a4fe941f4fad1ce8b8392625c6a12630))
* **opencode:** the triage ledger says INCOMPLETE (not run) too ([9f8ab8a](https://github.com/gurinderu/craft/commit/9f8ab8a4a02d52c727c92948ba2838c7bcd6af6c))
* **record:** stop reconstructing rigor a transcript cannot show ([3c56e60](https://github.com/gurinderu/craft/commit/3c56e60f6c4b79a71cff62d8b4ef6803bdbf9ac0))
* **review:** a docs-only diff needed no review — say that, don't cry INCOMPLETE ([36a258d](https://github.com/gurinderu/craft/commit/36a258dd40cab5c3fd8f82d1d4aa0b3c7547db7b))
* **review:** a gate that could not execute is INCOMPLETE, not Approve ([e01df19](https://github.com/gurinderu/craft/commit/e01df1981649a915df47ce1675945cc130f556bf))
* **review:** a missed prior round now says why, and a partial one is never it ([f9e4a4c](https://github.com/gurinderu/craft/commit/f9e4a4cfdd757b8774d50733ced9ee81a43d38d1))
* **review:** a retired dismissal is not a carried one, and the report must not say it is ([557b19e](https://github.com/gurinderu/craft/commit/557b19efffdf5474ff548592e86e8cd30f1a54e4))
* **review:** absorb both tracks through one accumulation, and prove the delivery is wired ([b639dce](https://github.com/gurinderu/craft/commit/b639dce1940e28b50ca56f870c5cfe206d52158c))
* **review:** an adjudication that cannot tell must not read as fixed ([761623a](https://github.com/gurinderu/craft/commit/761623a03dd78ad8c84a0b9df9edd0c199b79266))
* **review:** bound the verification wave ([9590a06](https://github.com/gurinderu/craft/commit/9590a06c6cfb0b4ae08933236cb6ef5d3640a7e3))
* **review:** bound the verification wave — an unbounded one turned the deadline into a retry storm ([7040418](https://github.com/gurinderu/craft/commit/7040418bf874dd47b88fa9ab9d0bb49e17287eb9))
* **review:** ciCovers is the covered subset, and a check name is not PARTIAL ([816f628](https://github.com/gurinderu/craft/commit/816f62851b457f7d37e9675c3fefdb6dd507aae5))
* **review:** classify uncovered files by real names, not by a shape source code shares ([4fc23d4](https://github.com/gurinderu/craft/commit/4fc23d4a821d85bf55622a2ab6d0b92831f24095))
* **review:** decide coverage before the pin, and stop the marker crying wolf ([03c3342](https://github.com/gurinderu/craft/commit/03c33422f21874eb561b9449389db7e332cd6f77))
* **review:** deliver an absorbed report to the adjudicator, and never absorb into a retired host ([e66a3c9](https://github.com/gurinderu/craft/commit/e66a3c936de7ba3f3aee64baee27ae0d7f63cb71))
* **review:** enforce the no-'.'-candidate invariant in the library, not the CLI ([f05ffa7](https://github.com/gurinderu/craft/commit/f05ffa7426ed6a974946132ef11368eb476431bb))
* **review:** find the prior round with code, not a prose recipe ([50d6fb4](https://github.com/gurinderu/craft/commit/50d6fb4f092755106e68df4cce00a89bed415ed2))
* **review:** find the prior round with code, not a prose recipe ([a2ba8e5](https://github.com/gurinderu/craft/commit/a2ba8e57b8f1cae97ddf831e5b15343eb2d70b95))
* **review:** give preflight a deadline it can survive, and close the ciCovers hole ([809b803](https://github.com/gurinderu/craft/commit/809b80327ba0de046c28a74c421113186e1f6383))
* **review:** give preflight a deadline it can survive, and close the ciCovers hole ([001b4f7](https://github.com/gurinderu/craft/commit/001b4f7f03c96f357fd9e8a0d316e0bdac047c9c))
* **review:** give the ledger a principled removal rule ([f82b355](https://github.com/gurinderu/craft/commit/f82b355a5fac54354c6d096cc1b92d8dd4ceba0f))
* **review:** give the ledger a principled removal rule ([c97e824](https://github.com/gurinderu/craft/commit/c97e8248c999a8cdcd1de51822e0782f82925101))
* **review:** harden the Scout size-bucket lookup and the plan log line ([3503d5c](https://github.com/gurinderu/craft/commit/3503d5ca0a791220004940ca6bfb2747c822e9f8))
* **review:** keep notRun rankable, and stop INCOMPLETE from firing on routine runs ([63f1778](https://github.com/gurinderu/craft/commit/63f17789891ba6d9a59e259b5f8dc20d45c339f0))
* **review:** keep the commit-status API in preflight's CI lookup ([2d4c6a0](https://github.com/gurinderu/craft/commit/2d4c6a0788182b3faa45ea18e29e7c97d9eba610))
* **review:** let Scout classify and the script budget ([b633f29](https://github.com/gurinderu/craft/commit/b633f2922265e72ab0e9cd9b35549cf4f15c5b19))
* **review:** let Scout classify and the script budget ([50864f7](https://github.com/gurinderu/craft/commit/50864f719ee5e6629372f5b60a758206bf5bb90d))
* **review:** make the PR-comment poster's outcome legible instead of silent ([f28a159](https://github.com/gurinderu/craft/commit/f28a1597c981c71aa80e777b8c755aa1cc6e4a2f))
* **review:** never return a verdict that claims more coverage than the run had ([2800378](https://github.com/gurinderu/craft/commit/280037821f44fe1973926c6f83f4cc0e402d061c))
* **review:** never return a verdict that claims more coverage than the run had ([c1bfd07](https://github.com/gurinderu/craft/commit/c1bfd07c320828803d4540c357dbbea886f096fa))
* **review:** never take a prior round from another repo, and never stop at the first rejection ([a309a73](https://github.com/gurinderu/craft/commit/a309a73face7ab1aac6bc3f96721231e28c99548))
* **review:** one normalizer for the language pin, and four honest labels ([592f0a0](https://github.com/gurinderu/craft/commit/592f0a023ddd010e4f79252d8f188a3594a5e8b2))
* **review:** stop the ledger from growing, and never let an unknown read as fixed ([dc79bd3](https://github.com/gurinderu/craft/commit/dc79bd37d3446c61d37ccae0b3c2736070565a6c))
* **review:** stop the union from appending what the ledger already carries ([b6713df](https://github.com/gurinderu/craft/commit/b6713df82dfed103aa5c4099479ea978c060b56d))
* **review:** verify the ledger survived transport, and log why a round was missed ([25f9eb3](https://github.com/gurinderu/craft/commit/25f9eb3ec8f1862c756003028ebd13064bf5fb64))
* **runs:** an empty verdict set is an outage, not an approval ([941c71d](https://github.com/gurinderu/craft/commit/941c71d2d7e80d648708dc976b6a69f792748a4a))
* **runs:** an unrecognised verdict must never aggregate into Approve ([b01fd40](https://github.com/gurinderu/craft/commit/b01fd405d0bdaf6093579ee455e5cfd4b79f796d))
* **rust-architecture-review:** the rubric gained the fourth verdict the agent already reports ([e6ccc16](https://github.com/gurinderu/craft/commit/e6ccc169da5da709b2ac85dd4d37da15a34e53fb))
* **rust-audit:** a Block is a Block in the summary too, not an absence of coverage ([6d538d3](https://github.com/gurinderu/craft/commit/6d538d34c2b6984482118ac91eae72287e941d54))
* **rust-audit:** a dead unused-crate verifier is not a refutation ([11feb69](https://github.com/gurinderu/craft/commit/11feb69be8a602eb2a9491e94f3944166f2a118b))
* **rust-audit:** a dead verifier is a hole, not a refutation ([db1cd16](https://github.com/gurinderu/craft/commit/db1cd16fa5ee00aeb0b59654a0df973e6658afd0))
* **rust-audit:** a dead verifier is a hole, not a refutation — at runtime ([0da08f9](https://github.com/gurinderu/craft/commit/0da08f9fd5079426892cd514db403babcc1c4d34))
* **rust-audit:** an INCOMPLETE summary names what WAS established first ([824d010](https://github.com/gurinderu/craft/commit/824d010f529048f5b0b8f19a28cd7de63b30f95e))
* **rust-audit:** read an inline verdict, and stop punishing off-vocabulary greens ([8154a47](https://github.com/gurinderu/craft/commit/8154a4796829644d953c20dee76c82acd5c6ed95))
* **rust-audit:** severity first, and read the verdict line, not the prose ([3f59798](https://github.com/gurinderu/craft/commit/3f59798967a4d5047266a35e0d30d17bbe3f3a50))
* **rust-audit:** tell the architecture dimension it may return INCOMPLETE (not run) ([830c6a1](https://github.com/gurinderu/craft/commit/830c6a13bad7533a397078f97e2ce4f7d1023c58))
* **telemetry:** a recovered index row must not be a run the index already holds ([43f80f4](https://github.com/gurinderu/craft/commit/43f80f44ab9706183c09009bd1c4fbbd8b79fa3c))
* **telemetry:** a trailing slash on project is not a second project ([0b9af9c](https://github.com/gurinderu/craft/commit/0b9af9cac7d33c7dd327442597c05c84b1ec1d9d))
* **telemetry:** repair the run index, and let a corrupt one be seen ([c3075cb](https://github.com/gurinderu/craft/commit/c3075cbfb06df19ede7e7349dad9fec87370e896))
* **telemetry:** repair the run index, and let a corrupt one be seen ([2eda56b](https://github.com/gurinderu/craft/commit/2eda56bc6ff643e83c105b262705dd9fea75db6e))
* **telemetry:** stamp the engine version on every workflow that files a record ([f32958e](https://github.com/gurinderu/craft/commit/f32958e643c81031d869de2657a1dd77b492e49e))
* **telemetry:** stamp the engine version on every workflow that files a run record ([e00a242](https://github.com/gurinderu/craft/commit/e00a242c094ec32fb51ac5e7315085130032742f))
* **triage-findings:** a dead validator leaves the finding unjudged, not deleted ([113044b](https://github.com/gurinderu/craft/commit/113044bc0d116f90fbd49985275c9d75ebbc4b02))
* **triage-findings:** re-inject the unjudged marker in the script, not by asking the model ([b2fe627](https://github.com/gurinderu/craft/commit/b2fe6272fbc4a674360d530b78897c27e61ccaad))
* **triage-findings:** re-validate a finding no agent ever judged ([c7ae46e](https://github.com/gurinderu/craft/commit/c7ae46ea63432e5493414bba0efad5cd89697f4f))
* **workflows:** a run where the work died is not a clean Approve ([2597d6b](https://github.com/gurinderu/craft/commit/2597d6b3e7c7ec3f2c1c29cb0bb0ac3403260d69))
* **workflows:** derive the inlined helper copies, and gate them against drift ([72e46b0](https://github.com/gurinderu/craft/commit/72e46b0501d992d389276fc9633142bb5f3064b4))
* **workflows:** derive the inlined helper copies, and gate them against drift ([82c3fe4](https://github.com/gurinderu/craft/commit/82c3fe478504a045247f7811092036d55b36305e))


### Performance Improvements

* **review:** make preflight ask each thing once ([60eeb31](https://github.com/gurinderu/craft/commit/60eeb31504d994688ff1cb595045a9cbd8b39b52))
* **review:** make preflight ask each thing once, and enforce its own budget ([2716dcd](https://github.com/gurinderu/craft/commit/2716dcd1d914f4012d7ac8da1c1155c26f9786c3))
* **review:** slide the verification window instead of marching in waves ([a3a30e5](https://github.com/gurinderu/craft/commit/a3a30e531341bd5abd5481cc569701aabb07e9a7))
* **review:** slide the verification window instead of marching in waves ([b5765a3](https://github.com/gurinderu/craft/commit/b5765a342d029f60295aa84721edf5862bf7327b))

## [0.16.0](https://github.com/gurinderu/craft/compare/v0.15.0...v0.16.0) (2026-08-04)


### Features

* **review:** write run records with a script, and checkpoint them as the run goes ([9ff972c](https://github.com/gurinderu/craft/commit/9ff972c02824becd0a92a28c3e1a8dcc4316894d))


### Bug Fixes

* **review:** a pre-existing advisory reports, it does not block ([8c57e2a](https://github.com/gurinderu/craft/commit/8c57e2a9a16da092ada5b74d393ae27657ba22ee))
* **review:** let the logger be told where craft lives ([de05551](https://github.com/gurinderu/craft/commit/de0555195eaa26da0a521166547b8124e83f1775))
* **review:** make preflight probe with commands, and on the real PATH ([95dbcb6](https://github.com/gurinderu/craft/commit/95dbcb64b00ad35665a91305889bbda2e17b8a1d))


### Performance Improvements

* decide a High on the pair that can decide it, fold same-spot duplicates ([99d50cd](https://github.com/gurinderu/craft/commit/99d50cdac60b35874bd8df59efcbf0fc674eb103))
* **review:** deadline every agent, verify in one wave, keep preflight cheap ([0373987](https://github.com/gurinderu/craft/commit/03739873c050c64bacf75cc4806a1dc141c0d9d9))
* **review:** make the Rust gate probe its environment before it compiles ([ae8a6ec](https://github.com/gurinderu/craft/commit/ae8a6ecb5d1e1b60ab3b7b12de8cb2e2c15af632))
* **review:** resolve the environment in one preflight step, and honour CI for security tools too ([0e9d9c5](https://github.com/gurinderu/craft/commit/0e9d9c5215700e0e9725570bdf71065c9d5cd792))

## [0.15.0](https://github.com/gurinderu/craft/compare/v0.14.0...v0.15.0) (2026-08-02)


### Features

* build profile review rules ([95a7ca7](https://github.com/gurinderu/craft/commit/95a7ca7b057289559d4cc4af15426e426d5e3c9d))
* catch build-profile divergence in the Rust review rubric ([fd16514](https://github.com/gurinderu/craft/commit/fd1651449ee3291866170d8f9d7eb0cfb7159e38))
* exclusion catalog, mirror walk, and measured severity magnitude ([13f07ed](https://github.com/gurinderu/craft/commit/13f07ed771e7fac98048545db013f7718f57877a))
* fix-completeness checks, control/attack proof, reachability route ([6294e44](https://github.com/gurinderu/craft/commit/6294e447613c4b6093fa10a1e52d88a820ec3e60))
* require findings to pin their off-site premise (whereChecked) ([8b3c45c](https://github.com/gurinderu/craft/commit/8b3c45c24fcf7dd041478c4fa6c84f31ed308182))
* stamp the engine version on run records; bound and CI-defer the gate ([c783149](https://github.com/gurinderu/craft/commit/c78314917ce41e16b5ff4e0601065a9708137d59))


### Bug Fixes

* distinguish a dead lens from a quiet one; cap low-value rule floods ([ce8ba77](https://github.com/gurinderu/craft/commit/ce8ba77b51884ce55d0fd9e39e6b58417ec5d230))
* narrow the under-call hatch, find CI by SHA, record per-round lens yield ([cd68a65](https://github.com/gurinderu/craft/commit/cd68a65be05534932404ebaffad5e83654ef4c85))
* NOISE section ranked precise lenses as noisy; lost records were silent ([4c76c9d](https://github.com/gurinderu/craft/commit/4c76c9dec5eb5e8509d790c22b912e4e89e25285))


### Performance Improvements

* route verification by verdict power; stop the logger retyping records ([a4029ce](https://github.com/gurinderu/craft/commit/a4029ce2e461dc3b674ad6ced57d07c32a430aa0))

## [0.14.0](https://github.com/gurinderu/craft/compare/v0.13.1...v0.14.0) (2026-07-20)


### ⚠ BREAKING CHANGES

* installing craft no longer pulls in superpowers, and craft skills no longer defer to it. Install your own process-discipline skills if you want that layer.

### Features

* make craft self-contained by dropping the superpowers dependency ([0e94eff](https://github.com/gurinderu/craft/commit/0e94efff116d3afc53960d33288a7f979c3a447e))

## [0.13.1](https://github.com/gurinderu/craft/compare/v0.13.0...v0.13.1) (2026-07-20)


### Bug Fixes

* **review:** close re-review coverage holes (full re-scan cadence + ledger-degradation guard) ([ee8cf79](https://github.com/gurinderu/craft/commit/ee8cf798000472fde4dddac6bc6873ac7a5d14e7))

## [0.13.0](https://github.com/gurinderu/craft/compare/v0.12.0...v0.13.0) (2026-07-19)


### Features

* **review:** adjudicate schema requires invariant+attack; add ATTACK_SCHEMA + lint guard ([cb6a394](https://github.com/gurinderu/craft/commit/cb6a394077a9b6ceec0e86bdb60238da900ae5cb))
* **review:** fix-completeness adjudication — invariant+attack method, red-team pass for resolved Crit/High priors ([34c5253](https://github.com/gurinderu/craft/commit/34c52536299c4a789fa43bd2b505567d844b46a1))


### Bug Fixes

* **review:** canonicalize prior-ledger severity for the verdict path, preserve identifiers in prompt fields, persist sources for strict re-review escalation ([9b14d67](https://github.com/gurinderu/craft/commit/9b14d6770f1a44d9a76c0c2803e7a283eef94bca))
* **review:** guard model-authored fields in the round-1 verifyPrompt ([873f8dd](https://github.com/gurinderu/craft/commit/873f8dd39cf1343c06f55e7b8e9fef262f608e9d))
* **review:** harden adjudicate track — demote contradictory resolved+attack, audit red-team death, reject empty-attack defeat, bound attack text ([bc5dd1b](https://github.com/gurinderu/craft/commit/bc5dd1ba4f95999a450389910fac0c6d10a210ee))
* **review:** sanitize all adjudicate-track text, audit every degraded verdict, harden why bookkeeping ([0733b07](https://github.com/gurinderu/craft/commit/0733b07b49c70fc56b714138e6d3fc06ac2b9b7e))
* **review:** sanitize model-authored fields at all three adjudicate prompt sites; cover still-open path; reconcile baseWhy comment ([ea44ad7](https://github.com/gurinderu/craft/commit/ea44ad79a1310629bf9c5d3a80281147c7e0f45d))
* **review:** shq/flatten all model-authored refs into shell + prompts (round 3b) ([af29dc5](https://github.com/gurinderu/craft/commit/af29dc586a2e40b4b50505507be64cf3e815e0a0))
* **review:** single-quote shell args in the carry-check git diff, validate ledger head ([f207a14](https://github.com/gurinderu/craft/commit/f207a149b14dbdd35c5728791be644cc6b291c00))
* **review:** stop baseWhy residue accreting when attack text echoes a marker ([6c11987](https://github.com/gurinderu/craft/commit/6c11987db83991c51d4b78d650744d08b5abd009))
* **review:** strip new why-suffixes in baseWhy, flatten file/severity into prompts, audit carry-death, case-insensitive severity gate ([363e76a](https://github.com/gurinderu/craft/commit/363e76ae93eb0d9ae9576694d422b114ceaa3229))

## [0.12.0](https://github.com/gurinderu/craft/compare/v0.11.0...v0.12.0) (2026-07-15)


### Features

* **review:** adjudicate track for prior-round findings ([f7b50e1](https://github.com/gurinderu/craft/commit/f7b50e1c552d15891827ba02667c5889d26b6d99))
* **review:** auto-detect re-review round with ancestor guard ([b0b1d9d](https://github.com/gurinderu/craft/commit/b0b1d9db989884e29f12bdf688c312f4a1b3da90))
* **review:** delta-scoped lenses and re-review report shape ([a558d8f](https://github.com/gurinderu/craft/commit/a558d8f1cfb4cc7a494faba7ba1761f05dc2e33e))
* **review:** disposition mapping and re-review verdict ([675ae5e](https://github.com/gurinderu/craft/commit/675ae5ef619d9805e95d35cc3b045acd8b9e68c7))
* **review:** fuzzy cross-round finding matching ([83b8958](https://github.com/gurinderu/craft/commit/83b8958638d0ed472e814ce7100e67f810a698aa))
* **review:** line-tolerant finding fingerprint helper ([187dff8](https://github.com/gurinderu/craft/commit/187dff874320236f24f2cddb7574ffccc602925e))
* **review:** persist full finding ledger with branch/head/round ([2a2f5c1](https://github.com/gurinderu/craft/commit/2a2f5c1bed08f1d4da23387d748bfae2681eaf1d))
* **review:** prior-round selection and index branch/head/round ([7e99f86](https://github.com/gurinderu/craft/commit/7e99f86bd82cfb4d5038c9eca13edde8f5d92b47))


### Bug Fixes

* **review:** carry ledger across rounds, decouple ledger schema, re-review-aware fallback + verdict ([5f4f883](https://github.com/gurinderu/craft/commit/5f4f8837ac87f02d8b94cd1f880bbf116768edbc))
* **review:** escape backticks in rust scoutRules so it evaluates to the intended string ([92ced71](https://github.com/gurinderu/craft/commit/92ced71579cb9e06b4e81aef9ec137e2425437ca))
* **review:** sync workflow indexProjection with branch/head/round ([fa14895](https://github.com/gurinderu/craft/commit/fa14895de88db0f2bd9cfba6b6f9aff0b75f3ebd))

## [0.11.0](https://github.com/gurinderu/craft/compare/v0.10.0...v0.11.0) (2026-07-15)


### Features

* **review:** add compat lens and sibling-divergence invariants clause ([2bf9064](https://github.com/gurinderu/craft/commit/2bf90643f60bff0515ee4bda5342b211c3e3e1b5))
* **review:** harden reconciler lens for requeue-gap and watch-poisoning ([3c5536e](https://github.com/gurinderu/craft/commit/3c5536e1a12b4fcb32f3e0e759e3e5e84c5ba88b))


### Bug Fixes

* **addressing-findings:** gather PR comments via GraphQL reviewThreads ([034493a](https://github.com/gurinderu/craft/commit/034493a9d7c9a22ad5705a5fc230db878cbee90e))

## [0.10.0](https://github.com/gurinderu/craft/compare/v0.9.0...v0.10.0) (2026-07-14)


### Features

* **analyze-runs:** rank lenses by per-lens refute rate ([515a198](https://github.com/gurinderu/craft/commit/515a198ba7e652bde4f8f2ab7c733110c2050ca5))

## [0.9.0](https://github.com/gurinderu/craft/compare/v0.8.0...v0.9.0) (2026-07-14)


### Features

* **review:** tighten api-idioms lens — high-value breaks over completeness nits ([ca8f28d](https://github.com/gurinderu/craft/commit/ca8f28d37cf94feb291dfcc6b0deb6d5535142f8))

## [0.8.0](https://github.com/gurinderu/craft/compare/v0.7.0...v0.8.0) (2026-07-14)


### Features

* **review:** staged cheap-model verification and per-lens refute telemetry ([9994907](https://github.com/gurinderu/craft/commit/999490749564e4e75175be47f36d7c4ecc970b2b))

## [0.7.0](https://github.com/gurinderu/craft/compare/v0.6.0...v0.7.0) (2026-07-14)


### Features

* **review:** add reconciler lens and a resurrection sweep for transient lens deaths ([8fb53b3](https://github.com/gurinderu/craft/commit/8fb53b33a216bcaef9c293ed594b608b1c702e95))
* **review:** harden the engine to catch invariant, coverage, spec & API-boundary defects ([e35d1fc](https://github.com/gurinderu/craft/commit/e35d1fcc1cc413974afad99fa975535d5847865e))

## [0.6.0](https://github.com/gurinderu/craft/compare/v0.5.0...v0.6.0) (2026-07-10)


### Features

* **observability:** add run-record analyzer for the self-improvement loop ([d9cc4d3](https://github.com/gurinderu/craft/commit/d9cc4d3ffa79f74d4db85e624a7a53ab23c5e3ba))


### Bug Fixes

* **review:** harden against missing plugin agent types; verify dep-context by reasoning ([2ca957e](https://github.com/gurinderu/craft/commit/2ca957e6cec9dc0d8056541b6b1855384786bb59))
* **review:** probe reviewer-agent up front; keep maintainability source through dedup ([9eb1fb2](https://github.com/gurinderu/craft/commit/9eb1fb2ecaa532e33d7ed09770ca700333214d39))

## [0.5.0](https://github.com/gurinderu/craft/compare/v0.4.1...v0.5.0) (2026-07-09)


### Features

* **review:** harden the engine against API deaths and close smoke-run gaps ([4d993bd](https://github.com/gurinderu/craft/commit/4d993bd70086082f7b6cc9174eebbd2b87734dc0))

## [0.4.1](https://github.com/gurinderu/craft/compare/v0.4.0...v0.4.1) (2026-07-09)


### Bug Fixes

* **review:** close verification blind spots found by the smoke run ([77834ae](https://github.com/gurinderu/craft/commit/77834aef0f4a2ae21c404f50e4883106c23a505c))

## [0.4.0](https://github.com/gurinderu/craft/compare/v0.3.0...v0.4.0) (2026-07-08)


### Features

* **nix-flakes:** add nix-flakes domain skill ([dbb6a01](https://github.com/gurinderu/craft/commit/dbb6a014c7191c17011c2ca9e67af8c113c619b4))
* **nix:** add nix-dev-env skill (devShells, direnv, linters) ([d807816](https://github.com/gurinderu/craft/commit/d8078163238c48678c2845059dfe9aa5ec4bd654))
* **nix:** add nix-packaging skill (derivations, builders) ([45e7cc4](https://github.com/gurinderu/craft/commit/45e7cc4bb4ed6722494a2962d331861713c59717))
* **nix:** add nix-review rubric skill rule catalog ([034585b](https://github.com/gurinderu/craft/commit/034585b6b5a19bb1cbaa5a12b15f64ec708373ed))
* **nix:** add nix-review workflow pin ([7c267b8](https://github.com/gurinderu/craft/commit/7c267b895cd422f80792e8e7e81f549ec322bd3f))
* **nix:** add nix-reviewer agent ([7e551d0](https://github.com/gurinderu/craft/commit/7e551d05eb54668a85eb1006697e1e6a26d82949))
* **nix:** add nixos skill (modules, home-manager, secrets) ([be27173](https://github.com/gurinderu/craft/commit/be271738fe34481eac05fde708f3a710f8116ecb))
* **review:** PROFILES.nix + auto-detect + multi-language merge ([1acda93](https://github.com/gurinderu/craft/commit/1acda932da8b03b991c9f9de574cbc1ef1eb3ff0))
* **rust-review:** security rigor floor, negative-space lens, INCOMPLETE tracking ([d0f9667](https://github.com/gurinderu/craft/commit/d0f96677ad45b3cf517b87076d55406d5773d229))
* **rust:** add rust-ml skill, ID-tagged review rule catalog, dependency-aware review ([6358b35](https://github.com/gurinderu/craft/commit/6358b350c1daeb15d2372ce5a8f7341be098aecb))


### Bug Fixes

* **nix-flakes:** drop arg shadow in example, offline checks.fmt, verbatim description ([372e7d0](https://github.com/gurinderu/craft/commit/372e7d06bd648950106aad37d610bb34e10fd8ad))
* **review:** restore negative-space plan.intent and rust cargo-mutants tests hint ([d88fae0](https://github.com/gurinderu/craft/commit/d88fae092b26f6b8cbc42b3def9c8e4ed96e43b7))

## [0.3.0](https://github.com/gurinderu/craft/compare/v0.2.0...v0.3.0) (2026-07-07)


### Features

* **strict-review:** add subscription-friendly adversarial diff review workflow ([4da7101](https://github.com/gurinderu/craft/commit/4da710188f21557d9f9264fc5d0766d10a634c4d))


### Bug Fixes

* **opencode:** make skill descriptions valid YAML ([eff3cd9](https://github.com/gurinderu/craft/commit/eff3cd95709b1be9ba05090a950138173e659d70))
* **opencode:** make skill descriptions valid YAML ([9969e57](https://github.com/gurinderu/craft/commit/9969e5731b5679c2f3eacaf9c9bd82f0901f571a))

## [0.2.0](https://github.com/gurinderu/craft/compare/v0.1.0...v0.2.0) (2026-06-30)


### Features

* **addressing-findings:** add the fix-loop skill entry ([0985716](https://github.com/gurinderu/craft/commit/09857161ec591a78ad7374a329be2629dae0ed0b))
* **models:** run security, miri, and review agents on Opus ([b14055b](https://github.com/gurinderu/craft/commit/b14055b44d1a9325f9ba80136a8b4a230a64a109))
* **models:** tier review agents by task across both hosts ([21522f0](https://github.com/gurinderu/craft/commit/21522f0c0855603ea93399ea9df0596888a1b1c6))
* **observability:** add explicit runtime field to records ([0e54fcd](https://github.com/gurinderu/craft/commit/0e54fcd4374f241ccbeec787c1927df2c0c8fc85))
* **observability:** emit a run record from rust-audit ([7b3c0c8](https://github.com/gurinderu/craft/commit/7b3c0c89dbfe8debd68703188c1b911119316c91))
* **observability:** emit a run record from rust-review (all paths) ([9aa2e04](https://github.com/gurinderu/craft/commit/9aa2e0488a23c021b144c60928c9bd9cc4dbc3a6))
* **observability:** emit run records from the triage-findings workflow ([dc77b01](https://github.com/gurinderu/craft/commit/dc77b0155501673764f04c8afb032761ed956105))
* **observability:** standalone agents self-log run records ([9407b47](https://github.com/gurinderu/craft/commit/9407b470c12ef2a54fd76c3f15de7dbe4aaa2259))
* **observability:** tested run-record shaping helpers ([f5e317b](https://github.com/gurinderu/craft/commit/f5e317b5b748f47f5d9bb38a503c467bcd512e22))
* **opencode:** /rust-audit and /triage-findings command entry points ([3396b2d](https://github.com/gurinderu/craft/commit/3396b2d01a85749cb763477be88a6779933647f2))
* **opencode:** add symlink installer (--project default, --global opt-in) ([e49c084](https://github.com/gurinderu/craft/commit/e49c0847ace7cc3e941836036e843c992af8ec8b))
* **opencode:** add the four review agent adapters ([98475d9](https://github.com/gurinderu/craft/commit/98475d95e9b32c9f86f51f39417623ec5ab1b0a4))
* **opencode:** bring review agents to parity with the Claude Code versions ([4668a0d](https://github.com/gurinderu/craft/commit/4668a0df1a52ecc65163804a0b97d50a732d3ccc))
* **opencode:** child-session fan-out with sequential fallback for [#8528](https://github.com/gurinderu/craft/issues/8528)/[#6573](https://github.com/gurinderu/craft/issues/6573) ([98b9e43](https://github.com/gurinderu/craft/commit/98b9e433819074dafb633cfb23cb0e26cfe000a3))
* **opencode:** emit run records from /rust-audit and /triage-findings ([29f7143](https://github.com/gurinderu/craft/commit/29f714394f10ffcf421596c823a01b2b0f36c2ac))
* **opencode:** plugin scaffold — register two tools, zero global hooks ([26e8293](https://github.com/gurinderu/craft/commit/26e8293620a5e1379f2cf27ceb154abd22b7f3f7))
* **opencode:** port the whole-project audit tool dimensions ([810e663](https://github.com/gurinderu/craft/commit/810e6637461f308381774b78a1be9a8792c9f768))
* **opencode:** run-record module for observability ([b1c1197](https://github.com/gurinderu/craft/commit/b1c1197ac7e4772dedf8a5a559d8da7a573d1d7d))
* **opencode:** rust-audit workflow — scout, fan out reviewers, synthesize ([512686d](https://github.com/gurinderu/craft/commit/512686d1e8620e9692a77971f40b7098e0a492ea))
* **opencode:** triage-findings workflow — validate per finding, render fix plan ([ff3dfed](https://github.com/gurinderu/craft/commit/ff3dfed2ffbca452dc152d5c5d873f0edd5fd4d2))
* **rust-audit:** carry gate provenance from review dimension into synthesis ([edccc3c](https://github.com/gurinderu/craft/commit/edccc3cbd4794d71577d1695bccc6e797396158f))
* **rust-audit:** crate-decomposition dimension (when/how to extract a crate) ([6181656](https://github.com/gurinderu/craft/commit/6181656b186ba064ffc5cda7a730ebed20df85b6))
* **rust-audit:** delegate the review dimension to the rust-review workflow ([c7d0120](https://github.com/gurinderu/craft/commit/c7d0120a6cd0c15a434bb0527f2c7b5afde7fc26))
* **rust-audit:** inter-crate contract review per dependency edge ([a05718a](https://github.com/gurinderu/craft/commit/a05718a14f907ac8a8b1b94bd400403951edd5b8))
* **rust-audit:** per-crate parallel review fan-out ([6de3882](https://github.com/gurinderu/craft/commit/6de38821caf4fb03b565567bde2c8abbb89ce15e))
* **rust-audit:** semver / build-matrix / deps / tests-cov tool dimensions ([3a1aeb8](https://github.com/gurinderu/craft/commit/3a1aeb842a6f2916674b36e1f37c27720639756c))
* **rust-audit:** surface dropped audit dimensions as NOT RUN ([79fee3b](https://github.com/gurinderu/craft/commit/79fee3b90c9fb1d356ea4c52c283ecb5ca62470f))
* **rust-audit:** synthesis + meta for the comprehensive dimension set ([c941c9b](https://github.com/gurinderu/craft/commit/c941c9b46291be98e0b09865e1b51e08cd98505a))
* **rust-audit:** verified unused-crate detection dimension ([227b98c](https://github.com/gurinderu/craft/commit/227b98cedb78228b5013e3462b754169627a806b))
* **rust-concurrency:** note parking_lot as the non-poisoning lock alternative ([1e3067f](https://github.com/gurinderu/craft/commit/1e3067fd3362c3985c8d505494e6cfce44477f69))
* **rust-embedded:** add bare-metal/MCU no_std domain skill ([4639466](https://github.com/gurinderu/craft/commit/46394669bbc31d989cfced8ff28d2cbb875b24dc))
* **rust-miri:** consume a green CI miri check when present ([7d44d8b](https://github.com/gurinderu/craft/commit/7d44d8bd535e94562f5414265f5c2682efe3946c))
* **rust-navigation:** add LSP navigation skill, lifecycle patterns, 3-strike rule ([affe3c7](https://github.com/gurinderu/craft/commit/affe3c7814a60c10d0e73acbb9b43fc16b5332a8))
* **rust-performance:** add allocator swap, buffered I/O, dhat, and more ([5163b56](https://github.com/gurinderu/craft/commit/5163b56b622288cc74af8ad0d3b5823231b528d0))
* **rust-performance:** add arenas, compact strings, PGO, SIMD, code layout ([9e830db](https://github.com/gurinderu/craft/commit/9e830dbcca404d8855bfc2961628c8c60b48444b))
* **rust-review:** add maintainability lens with strict presumption-of-block mode ([47c0e54](https://github.com/gurinderu/craft/commit/47c0e5472ae0d62df3f5f06ea338ca8c15425843))
* **rust-review:** add public-API design pass against the Rust API Guidelines ([a20e967](https://github.com/gurinderu/craft/commit/a20e9676ac1c183909eae7e8ac8e66a576107d8b))
* **rust-review:** add semgrep as a SAST seed source in the gate ([ad1b794](https://github.com/gurinderu/craft/commit/ad1b794b9986545c40b5ed13ad54481127c3fe5d))
* **rust-review:** adversarial + self-verification with Confirmed/Suspected tiers ([aec5934](https://github.com/gurinderu/craft/commit/aec593438cfa3e4447656596eaa8e9998b54b3ec))
* **rust-review:** calibrated synthesis, completeness critic, optional PR comments ([b7cc758](https://github.com/gurinderu/craft/commit/b7cc758fb8d8cf65adc9c339b0440975a429dc66))
* **rust-review:** CI-aware gate phase with tool-grounded seed findings ([1cad7bc](https://github.com/gurinderu/craft/commit/1cad7bc04e750c62f39fba0208b13afdc20d1b32))
* **rust-reviewer:** consume CI gate signal, fall back to local ([48ddf57](https://github.com/gurinderu/craft/commit/48ddf573a0a3ecce1a7e20b54ac19efad2f31724))
* **rust-review:** loop-until-dry rounds with cross-round dedup ([fbfe6f8](https://github.com/gurinderu/craft/commit/fbfe6f8981aaff9a44f7ddab214d015a450f66c9))
* **rust-review:** make the mechanical gate CI-aware (canonical protocol) ([9108544](https://github.com/gurinderu/craft/commit/910854417206e4cad730c9001fbaec458680da8c))
* **rust-review:** optional path arg to scope the review to one crate ([3a7a10b](https://github.com/gurinderu/craft/commit/3a7a10b92eabf0d2eefd548400b8a6c976db70f5))
* **rust-review:** per-lens fan-out with context expansion and blast-radius ([32fe19d](https://github.com/gurinderu/craft/commit/32fe19d87139ce7e0ae492772ba866db6282a2bf))
* **rust-review:** scaffold elastic review workflow with scout phase ([f3d935b](https://github.com/gurinderu/craft/commit/f3d935bafa502a7a7979391d471c9371c63e1a3c))
* **rust-security-scanner:** consume CI audit/deny checks when green ([e885518](https://github.com/gurinderu/craft/commit/e88551861c71af045c7a7995a0046750aec4be23))
* **triage-findings:** add the triage→fix-plan workflow ([3cef3b9](https://github.com/gurinderu/craft/commit/3cef3b9ac1c7e63e076ccdb6db12857461aa756c))


### Bug Fixes

* **observability:** hoist stripInternal; document gate/dimensions-scope record fields ([8280220](https://github.com/gurinderu/craft/commit/828022002aec516f3535e68f1d5d30ede52d31dd))
* **opencode:** fail-safe unsafe detection in rust-audit (run Miri when detection doesn't resolve) ([ef66979](https://github.com/gurinderu/craft/commit/ef6697921b1e0a5a1d9505eb14c3a273f1076815))
* **opencode:** non-numeric skill count in docs; guard extractText against array SDK responses ([8650b6d](https://github.com/gurinderu/craft/commit/8650b6d29bc93a11d888b881d39783f7a0036413))
* **opencode:** read triage locator via FS, not a shell (closes command injection) ([83f2d66](https://github.com/gurinderu/craft/commit/83f2d6604151d7fc290f0cb5c5f5cf7e57ec28ab))
* **opencode:** word-boundary parseVerdict to avoid prose false-positives ([31d3071](https://github.com/gurinderu/craft/commit/31d307134a3a822787b122847af00ce4601780f9))
* **plugin:** qualify superpowers dependency with its marketplace ([96faaa6](https://github.com/gurinderu/craft/commit/96faaa6a31983376d099341427761534b4979259))
* **review:** accumulate critic dropped count; harden triage null paths ([43d4e79](https://github.com/gurinderu/craft/commit/43d4e79aafe309878b7d1008f68bbe462607ad34))
* **rust-audit:** guard against null agent results ([4027c3b](https://github.com/gurinderu/craft/commit/4027c3b110838d53cd60b5de69057b70a8689e53))
* **rust-audit:** qualify agentType with the craft plugin prefix ([94367e2](https://github.com/gurinderu/craft/commit/94367e2ac7b5d4f9dc5cc3275ac6034650130855))
* **triage-findings:** accept args passed as a JSON string, not just an object ([23bc540](https://github.com/gurinderu/craft/commit/23bc540b352a2051ada5c3b2144f51bf896f8dd9))
