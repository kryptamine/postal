# Changelog

## [0.30.0](https://github.com/kryptamine/postal/compare/v0.29.0...v0.30.0) (2027-01-02)


### Features

* **imap:** keep Gmail labels current with the server ([e4cef95](https://github.com/kryptamine/postal/commit/e4cef957665dbb7a98cff42e7c1d1cad6874bf5d)), closes [#536](https://github.com/kryptamine/postal/issues/536)
* **search:** find Messages by `label:` ([e4f35ff](https://github.com/kryptamine/postal/commit/e4f35ff70a2058edd9ed3b0eb05999b3a9e96075)), closes [#539](https://github.com/kryptamine/postal/issues/539)
* **ui:** create a Gmail Label from the popup ([9732344](https://github.com/kryptamine/postal/commit/9732344e84649aaddba1bc39b5c09a32b1db7975)), closes [#538](https://github.com/kryptamine/postal/issues/538)
* **ui:** give each Gmail Label a colour it keeps ([19c217b](https://github.com/kryptamine/postal/commit/19c217b6f8c2b7dd3ff43bcfd15b5628b2e4603c))
* **ui:** name a popup's keys inside it, the same way in each ([81fd44e](https://github.com/kryptamine/postal/commit/81fd44eb34dc86bdea5c7e78097aa13e7997fc18))
* **ui:** put Gmail Labels on and take them off with `t` ([b567067](https://github.com/kryptamine/postal/commit/b5670675e72437163ddb1cdcfb6b857225679503)), closes [#537](https://github.com/kryptamine/postal/issues/537)
* **ui:** say in plain words what each key does in the help ([da1d6ad](https://github.com/kryptamine/postal/commit/da1d6ad6fe9c3dca8dab2c95adab5523e7508e4c))
* **ui:** say in the Labels popup what its keys do now ([2c89efd](https://github.com/kryptamine/postal/commit/2c89efd083f5715cb9d343183b11e6efde9f4f1a))
* **ui:** show a message's Gmail labels ([decb85b](https://github.com/kryptamine/postal/commit/decb85b017dcb2e071d3eb3793c595c66c550379)), closes [#535](https://github.com/kryptamine/postal/issues/535)


### Bug Fixes

* **cache:** keep the row an Undo put back beside other Messages ([5f5bbea](https://github.com/kryptamine/postal/commit/5f5bbea5d4958ed54c77f56341678684b2775144))
* **cache:** keep the row an Undo put back in an emptied Folder ([991e09d](https://github.com/kryptamine/postal/commit/991e09de0c96e7b054f83cd67419fd05b5bf9b3e))
* **imap:** drop a Label whose name Gmail does not allow ([640c3eb](https://github.com/kryptamine/postal/commit/640c3ebc1e78ac8d2efbefeb8c7d30524f1e47bb))
* **imap:** open folders with a quote or backslash in the name ([38dbf53](https://github.com/kryptamine/postal/commit/38dbf530541b7f3db3def2095d695a0bdfaee264))
* **imap:** read Labels again at once when one is found gone ([b669dc2](https://github.com/kryptamine/postal/commit/b669dc2b6be30a1a327704a51907c8477ad378dc))
* **imap:** show a Label renamed or deleted on the web ([fdbbbf9](https://github.com/kryptamine/postal/commit/fdbbbf969f85c72646959b8409c5ec24605d4a4d))
* say a log is truncated when it fills to the byte ([f97e3df](https://github.com/kryptamine/postal/commit/f97e3dfb41354df2cbbdd6858eb30a1061b60121))
* **ui:** find a name with a backslash that is not ASCII ([f538944](https://github.com/kryptamine/postal/commit/f53894412cd03b72517c4f2f4f753fa41d28d0c9))

## [0.29.0](https://github.com/kryptamine/postal/compare/v0.28.1...v0.29.0) (2026-12-31)


### Features

* **nix:** flake building the postal package and its checks ([ab2ccfb](https://github.com/kryptamine/postal/commit/ab2ccfb3332fab6265adb7bcf2bbb4fae2d33564)), closes [#523](https://github.com/kryptamine/postal/issues/523)
* **nix:** leave updates of a Nix install to Nix ([50baf94](https://github.com/kryptamine/postal/commit/50baf9492e83bb84bf772af56bfbe91a524268cb))
* **nix:** tell a Nix install of a newer Release ([574cd9f](https://github.com/kryptamine/postal/commit/574cd9f5c70ec6929e61c19143e00427a568110f))


### Bug Fixes

* **nix:** keep the module's marker outside config.toml ([3f36d8b](https://github.com/kryptamine/postal/commit/3f36d8b4fb55109dea7b7ff16185615d23cd019e)), closes [#523](https://github.com/kryptamine/postal/issues/523)
* **nix:** pass over the store's own directory on PATH ([a6124a9](https://github.com/kryptamine/postal/commit/a6124a9d436d51e535a474aa90773f18682ba043))

## [0.28.1](https://github.com/kryptamine/postal/compare/v0.28.0...v0.28.1) (2026-12-30)


### Bug Fixes

* **cli:** keep mailto: links working after a package manager's upgrade ([99406a2](https://github.com/kryptamine/postal/commit/99406a22a8e7574d443cf32f8be76d06e6a623c0)), closes [#509](https://github.com/kryptamine/postal/issues/509)
* **cli:** know a mise binary without mise's variables ([0c390a6](https://github.com/kryptamine/postal/commit/0c390a63a2bdf85087e401666146d35c142ef2dc)), closes [#508](https://github.com/kryptamine/postal/issues/508)
* **cli:** leave a Homebrew or mise binary to its manager ([915ca62](https://github.com/kryptamine/postal/commit/915ca624d410019c37fccc85c0ff85c33535df85)), closes [#508](https://github.com/kryptamine/postal/issues/508)
* **nvim:** stop an agent that never starts ([#503](https://github.com/kryptamine/postal/issues/503)) ([464bcbf](https://github.com/kryptamine/postal/commit/464bcbffbace8ebc198c10606259f0f340e82e91))
* **render:** keep the control characters of a mail off the terminal ([926c75e](https://github.com/kryptamine/postal/commit/926c75efab3c8975ebefb1ff7b7daa13b26fdd61))


### Performance Improvements

* **cache:** find a Message's copies without reading its Account ([ca5b077](https://github.com/kryptamine/postal/commit/ca5b077a85945ed19e057f1cab4a795a954498a7))
* **cache:** weigh the cached bodies by their index alone ([a52ef53](https://github.com/kryptamine/postal/commit/a52ef531afae369dc13b897232708f0f3631a4cb))

## [0.28.0](https://github.com/kryptamine/postal/compare/v0.27.0...v0.28.0) (2026-12-29)


### ⚠ BREAKING CHANGES

* **nvim:** `:PostalAgent` needs `claude-agent-acp` on PATH. An agent's `npx` option is now `npm`, shown in the hint and never run; to keep npx, set `cmd = { "npx", "-y", "<package>" }`.

### Features

* **nvim:** stop fetching a missing agent through npx ([3357639](https://github.com/kryptamine/postal/commit/335763999328743109189539ec81754cf5751a13))


### Bug Fixes

* **nvim:** show the url of an agent that names no package ([da8bf55](https://github.com/kryptamine/postal/commit/da8bf557d8b7c969ae1949c39678eeb18c2cbd9b))

## [0.27.0](https://github.com/kryptamine/postal/compare/v0.26.1...v0.27.0) (2026-12-28)


### Features

* star a Message with `*` ([ee6a2de](https://github.com/kryptamine/postal/commit/ee6a2dec6febbd79d7a6fdd3c309601aaca0841c)), closes [#496](https://github.com/kryptamine/postal/issues/496)


### Bug Fixes

* **deps:** move the Linux keychain to zbus 6 ([55a11b0](https://github.com/kryptamine/postal/commit/55a11b057e1aabd5fc79c09e65278c5b56bbe9c4))

## [0.26.1](https://github.com/kryptamine/postal/compare/v0.26.0...v0.26.1) (2026-12-27)


### Bug Fixes

* **release:** let the lock go before Postal restarts ([dc2454f](https://github.com/kryptamine/postal/commit/dc2454f6f42d0f08ae187135ab0dad3b4642d582)), closes [#473](https://github.com/kryptamine/postal/issues/473)
* **smtp:** send a Message whose hold runs out while the sync is busy ([d9b5683](https://github.com/kryptamine/postal/commit/d9b5683f36e14fe78bdf5ff909075954d30881e5))
* **ui:** wait longer for the terminal's background colour ([92b2113](https://github.com/kryptamine/postal/commit/92b21134e47a0e12614d04d8d7f833378b217c14)), closes [#473](https://github.com/kryptamine/postal/issues/473)

## [0.26.0](https://github.com/kryptamine/postal/compare/v0.25.2...v0.26.0) (2026-12-25)


### Features

* **cli:** save an attachment to a file ([ef17f76](https://github.com/kryptamine/postal/commit/ef17f7647eb31001c380a1510d6a8fa360065255)), closes [#477](https://github.com/kryptamine/postal/issues/477)
* **demo:** give the newsletter a chart, cards and two buttons ([9671c68](https://github.com/kryptamine/postal/commit/9671c684104bf547209f201d0484257bd715e7d2))
* **nvim:** let the agent read attachments ([68377fb](https://github.com/kryptamine/postal/commit/68377fbc02a138737f282e292ee60fb1317ecab6)), closes [#477](https://github.com/kryptamine/postal/issues/477)
* **nvim:** widen the agent's pane ([9b7ba1a](https://github.com/kryptamine/postal/commit/9b7ba1a2c7ed16c5db451d090cd6ea21fafd6e41))
* **render:** break a centred block of two lines evenly ([64a1f57](https://github.com/kryptamine/postal/commit/64a1f57f4a8f480c1eb1c0631daa3d5351379778)), closes [#461](https://github.com/kryptamine/postal/issues/461)
* **render:** close every section frame and drop rules that part nothing ([c49cded](https://github.com/kryptamine/postal/commit/c49cded561e320b2640e46993d21ed157cc341b3)), closes [#458](https://github.com/kryptamine/postal/issues/458)
* **render:** diff and count the final rows of the rendered View ([d8bdba5](https://github.com/kryptamine/postal/commit/d8bdba552ed1784e98fd08d0fffaa3cad10f7244)), closes [#457](https://github.com/kryptamine/postal/issues/457)
* **render:** drop the caption of a bar of icons that went ([02e43a5](https://github.com/kryptamine/postal/commit/02e43a5ef7420eb3e709cbe0b10681c44155f986)), closes [#461](https://github.com/kryptamine/postal/issues/461)
* **render:** give the width of a gone picture's column to its row ([b45e3b5](https://github.com/kryptamine/postal/commit/b45e3b51887c6463c020d4c89fcc1bbe85fd803a)), closes [#460](https://github.com/kryptamine/postal/issues/460)
* **render:** keep columns that fit in px in one row ([a1a88b2](https://github.com/kryptamine/postal/commit/a1a88b269e4e2a9b1ee52ac6a795d365be7f0b2d)), closes [#460](https://github.com/kryptamine/postal/issues/460)
* **render:** part cards and close up lists of one-line rows ([ce15da7](https://github.com/kryptamine/postal/commit/ce15da725f225889432fae59bf9a520800202b63)), closes [#460](https://github.com/kryptamine/postal/issues/460)
* **render:** read a grey against what its fill allows ([b2bb8f6](https://github.com/kryptamine/postal/commit/b2bb8f6d07cfae3a90549f5234ff7f1e81da764d)), closes [#461](https://github.com/kryptamine/postal/issues/461)
* **render:** set a button off the words round it ([411261f](https://github.com/kryptamine/postal/commit/411261fd07913fa8e4e1c2bc1cc5462ff6e17d91)), closes [#459](https://github.com/kryptamine/postal/issues/459)
* **render:** set an address and five more elements as blocks ([aaceb7e](https://github.com/kryptamine/postal/commit/aaceb7ebfec80d16abe74e636b8a9e8ed303d948)), closes [#461](https://github.com/kryptamine/postal/issues/461)
* **render:** set lone right-aligned text left ([0cec155](https://github.com/kryptamine/postal/commit/0cec155568a13f873633a31b4d719780c35c87f4)), closes [#460](https://github.com/kryptamine/postal/issues/460)
* **render:** tell a heading by the words under it ([c7afeaa](https://github.com/kryptamine/postal/commit/c7afeaa5f62fc3b52fdd05ddbc79932301bde52e)), closes [#461](https://github.com/kryptamine/postal/issues/461)
* **ui:** click in reading and the popups ([1036caf](https://github.com/kryptamine/postal/commit/1036caf5999a91474ab1b31364616fd478cca32a)), closes [#448](https://github.com/kryptamine/postal/issues/448)
* **ui:** copy a highlight without the wraps postal added ([981f0d9](https://github.com/kryptamine/postal/commit/981f0d99da1bcaea532070e28f6bb492b82dd3a0)), closes [#447](https://github.com/kryptamine/postal/issues/447)
* **ui:** highlight text of a mail and copy it ([6e79b6f](https://github.com/kryptamine/postal/commit/6e79b6ff6c32a53d55c9d3dd6b7eedae0cece34d)), closes [#446](https://github.com/kryptamine/postal/issues/446)
* **ui:** open links and attachments with a click ([0ca50da](https://github.com/kryptamine/postal/commit/0ca50da21e57e9b590101feea8491dd298734a0d)), closes [#445](https://github.com/kryptamine/postal/issues/445)
* **ui:** scroll with the wheel what is under the pointer ([7f60410](https://github.com/kryptamine/postal/commit/7f6041021f949dc2f2db91d2cf980025ef56e2ee)), closes [#445](https://github.com/kryptamine/postal/issues/445)
* **ui:** select a row with a click, open it with a double click ([160d6e3](https://github.com/kryptamine/postal/commit/160d6e35bce8c02c0440171e63827e0dda60f5b6)), closes [#448](https://github.com/kryptamine/postal/issues/448)
* **ui:** take the mouse from the terminal ([7555329](https://github.com/kryptamine/postal/commit/7555329a61baaf93814a2bf8884ad2a2df35bcfb)), closes [#445](https://github.com/kryptamine/postal/issues/445)


### Bug Fixes

* **cli:** say when a Message is known only from its Thread ([d88f48a](https://github.com/kryptamine/postal/commit/d88f48a1ca9e46b4189218137a6898b448f99b70)), closes [#477](https://github.com/kryptamine/postal/issues/477)
* **demo:** size the stills for the terminal's new font ([d48d7d1](https://github.com/kryptamine/postal/commit/d48d7d1c0917ac36ce25d42f75b64c9c446929a8))
* **demo:** step over the From line in the tapes ([3b2e016](https://github.com/kryptamine/postal/commit/3b2e01605293e266b18ca20d1bb7334916fb1da2))
* **nvim:** answer a fetch whose chat has ended ([145b7b0](https://github.com/kryptamine/postal/commit/145b7b09f9288a832ed9fe5df872d7a6db7b2790)), closes [#477](https://github.com/kryptamine/postal/issues/477)
* **preview:** drop the row of a Message the server no longer has ([19748e6](https://github.com/kryptamine/postal/commit/19748e6c23293527dc94cafa815b4dbad91a394f)), closes [#470](https://github.com/kryptamine/postal/issues/470)
* **render:** close a bordered box that lacks an edge ([b09c8f5](https://github.com/kryptamine/postal/commit/b09c8f57e57e044b2347e3039e591d9250ecaa02)), closes [#458](https://github.com/kryptamine/postal/issues/458)
* **render:** draw a row's rule once and keep forms small ([287b265](https://github.com/kryptamine/postal/commit/287b2655f26a7b362237a7e4136063aad9b4035d))
* **render:** keep a bracket that a link to join by opens ([4d97b80](https://github.com/kryptamine/postal/commit/4d97b808fb1710c116c55ef21c14854bfd09e5ff))
* **render:** keep a deeply nested mail from ending Postal ([e879fcb](https://github.com/kryptamine/postal/commit/e879fcb08d7e33bd5c5454d20aae29715d46fe24))
* **render:** keep a section whole under a fill of its own colour ([b16d091](https://github.com/kryptamine/postal/commit/b16d091f209c83450f5e260152ed9f94d15ba76a)), closes [#458](https://github.com/kryptamine/postal/issues/458)
* **render:** keep a stretched button on one row of fill ([f8ba53a](https://github.com/kryptamine/postal/commit/f8ba53a9fde2b34f1d890dff36a6d2ae7810f029)), closes [#459](https://github.com/kryptamine/postal/issues/459)
* **render:** keep the breaks of a line right in a copy ([02c65bd](https://github.com/kryptamine/postal/commit/02c65bd4aef32de9436274367257c747779a7835)), closes [#447](https://github.com/kryptamine/postal/issues/447)
* **render:** let a stacked cell grow with its words ([f3c539c](https://github.com/kryptamine/postal/commit/f3c539c65225febce1674a50cd74a66c82407344)), closes [#460](https://github.com/kryptamine/postal/issues/460)
* **render:** limit the memory a layout may take ([8126168](https://github.com/kryptamine/postal/commit/8126168daf2be6a5e21106683f5540c603941879))
* **render:** mark a link on the cells its words are drawn on ([07df37d](https://github.com/kryptamine/postal/commit/07df37d78405d6bd0617e5a9d29be49bc4132fb3)), closes [#461](https://github.com/kryptamine/postal/issues/461)
* **sync:** compare the cached UIDs with the server's on every resync ([264ee5d](https://github.com/kryptamine/postal/commit/264ee5d994404044cab9e526d8c5fec675637190)), closes [#470](https://github.com/kryptamine/postal/issues/470)
* **ui:** keep a row in place when an emoji is drawn over text ([88f2ccd](https://github.com/kryptamine/postal/commit/88f2ccd93882556e63903839d752f8ed9d657705))
* **ui:** read a key that comes together with a resize ([982a659](https://github.com/kryptamine/postal/commit/982a659da5478acccb2786fe766e3162327c9512))

## [0.25.2](https://github.com/kryptamine/postal/compare/v0.25.1...v0.25.2) (2026-12-23)


### Bug Fixes

* **cache:** keep the bodies of two Folders under one UIDVALIDITY apart ([54b5d3f](https://github.com/kryptamine/postal/commit/54b5d3fd4a20e64eab4054bb82f58b697373fbe9))
* **cache:** keep the UIDVALIDITY of a moved Message beside its UID ([d246f3d](https://github.com/kryptamine/postal/commit/d246f3ddd9bc4509088e69cb7027d0fbbf505a2e))
* **cache:** undo a move out of a Folder renumbered since ([8e62c87](https://github.com/kryptamine/postal/commit/8e62c878c60b800c0d2deb81613c2afac1e3d5db))
* **cpp:** move the margins snap.cpp no longer reads ([f458911](https://github.com/kryptamine/postal/commit/f45891147d4d6c0227214718f062a037b3dd8d4a))
* **imap:** cache a renumbered Folder anew ([3aaf27a](https://github.com/kryptamine/postal/commit/3aaf27a05fc292f3f88cd6b56cc2ac6135047e21))
* **imap:** check that cached UIDs still name their Messages ([e104a78](https://github.com/kryptamine/postal/commit/e104a7813e3942f5da3369f68c18ab87fe8eb870))
* **imap:** hold work queued by old UIDs back from new Messages ([2031741](https://github.com/kryptamine/postal/commit/2031741c5310df00e7ecc03016f0b90be2c7e9fd))
* **imap:** index past a Folder that does not open ([7bdcbd6](https://github.com/kryptamine/postal/commit/7bdcbd6eed4348d15d4b7785b6c4266c2aecb0b2))
* **imap:** never report a Folder gone after its resync ([41e8ed2](https://github.com/kryptamine/postal/commit/41e8ed28bf7af2c920f159971a45f44771a5a964))
* **imap:** refetch a renumbered Folder whichever work opened it ([96e9e10](https://github.com/kryptamine/postal/commit/96e9e10486b9049b87bec720e0e7bea757ac799c))
* **imap:** start a resync over when its Folder was refetched under it ([d103505](https://github.com/kryptamine/postal/commit/d10350547964aba30a9d90a0831346effb9ebbc2))
* **imap:** tell a dropped connection from a Folder without a UIDVALIDITY ([fcdb13f](https://github.com/kryptamine/postal/commit/fcdb13f2d0503731da196a96b2d697324ad753e9))
* **imap:** walk a Folder again when the sync connection cached it anew ([5723f72](https://github.com/kryptamine/postal/commit/5723f7224140dd4fc3523abfa96debc699b0ef7c))

## [0.25.1](https://github.com/kryptamine/postal/compare/v0.25.0...v0.25.1) (2026-12-20)


### Bug Fixes

* **imap:** open the Folder again for a body never told of ([a43f871](https://github.com/kryptamine/postal/commit/a43f871a8ea0088ccc08a31d120fbc666d23cda4))
* **imap:** open the Folder anew before asking for a newer Message ([7919f3b](https://github.com/kryptamine/postal/commit/7919f3b7014e35824645e7f82fb1b469505c3acf))

## [0.25.0](https://github.com/kryptamine/postal/compare/v0.24.1...v0.25.0) (2026-12-18)


### Features

* **compose:** show and change the sending Account with a From line ([9fc689a](https://github.com/kryptamine/postal/commit/9fc689a90d4d9ee4a6047f42c41c288975bbf4f1)), closes [#425](https://github.com/kryptamine/postal/issues/425)


### Bug Fixes

* **takeover:** ask for the terminal's name again when macOS balks ([bdbd346](https://github.com/kryptamine/postal/commit/bdbd346f39d7424696dcab42af7dde18c82f66d1))
* **ui:** name every key Settings and the Folder Picker take ([07b6905](https://github.com/kryptamine/postal/commit/07b69053c1d21727a1010761bd469535dea1d93f)), closes [#416](https://github.com/kryptamine/postal/issues/416)

## [0.24.1](https://github.com/kryptamine/postal/compare/v0.24.0...v0.24.1) (2026-12-17)


### Performance Improvements

* **log:** hold 8,192 waiting log lines, not 128,000 ([be59af5](https://github.com/kryptamine/postal/commit/be59af5c7380a0e8eab1f7f5a89e4861ba8034b6))
* **render:** keep a layout process waiting for the next mail ([55341eb](https://github.com/kryptamine/postal/commit/55341ebf7535efa32af559a60232cd4a70722680))

## [0.24.0](https://github.com/kryptamine/postal/compare/v0.23.0...v0.24.0) (2026-12-17)


### Features

* **landing:** draw the speed limits in screen frames ([4377cea](https://github.com/kryptamine/postal/commit/4377cea2b98d7595353e3ac4d5adc3bbf838accc))
* **render:** drop the bar of network icons over a mail's footer ([5b6dc48](https://github.com/kryptamine/postal/commit/5b6dc487b4a20a6eddc2954bed038edc0c4f027c))


### Bug Fixes

* **landing:** keep the install section inside a phone's width ([afd9699](https://github.com/kryptamine/postal/commit/afd9699b9ef2860a4fe9f7c5131d844082ff6ed4))
* **landing:** put the copy button under the command on a phone ([7c60481](https://github.com/kryptamine/postal/commit/7c6048182031e794dfebc11460b2d86172cc86ca))
* **render:** collapse margins through a list item and an empty block ([928a1f8](https://github.com/kryptamine/postal/commit/928a1f856f733c1f4151111f42b57d49877e9174))
* **render:** draw a fill under half a row high as a rule ([a81462f](https://github.com/kryptamine/postal/commit/a81462fc202c89e0d66964abe184fe7225908419))
* **render:** draw a small ring or box with no words as a swatch ([32f0228](https://github.com/kryptamine/postal/commit/32f0228e171b1fe97abc51fdad441bdf6aeada2a))
* **render:** drop sub-column padding round a page-light inline fill ([f569c92](https://github.com/kryptamine/postal/commit/f569c92bb22d18bc2a157988b500818eb7a207d6))
* **render:** give a stacked row's cells the first cell's alignment ([743a6b4](https://github.com/kryptamine/postal/commit/743a6b4b3d29aad6a77fb24065198a8d4b5b8859))
* **render:** give viewport-height units no length ([b9e4843](https://github.com/kryptamine/postal/commit/b9e4843329a463739cad4e08e1e6a244d388d4c4))
* **render:** ignore min-width and max-width on a table cell ([d9c9117](https://github.com/kryptamine/postal/commit/d9c911790208229f12c930f0cbcc62b3e3a7d615))
* **render:** keep a band that held a logo from becoming a button ([c78bb28](https://github.com/kryptamine/postal/commit/c78bb2881171bf4759a8a35f3a3187798eb909dc))
* **render:** keep the alt of an icon that stands inside a sentence ([e98a4dc](https://github.com/kryptamine/postal/commit/e98a4dc18138046a7906db13bcac4c29d5cfb802))
* **render:** let a box over a background image shrink to its words ([8800f27](https://github.com/kryptamine/postal/commit/8800f27ac58b30a050410fcaa6c301b8b3c8336d))
* **render:** let a picture's box shrink though a space sits beside it ([ccd1b72](https://github.com/kryptamine/postal/commit/ccd1b7283544604a90fd3a2273f1568b96aaea0b))
* **render:** reset a table's font in quirks mode only ([35a64a6](https://github.com/kryptamine/postal/commit/35a64a6dbaeaf744e70d695ec4e2203c6de1798a))
* **render:** stack a floated cell a mobile style sets full width ([3c89b74](https://github.com/kryptamine/postal/commit/3c89b7482c2aa41f393a1f85abd752ad5267dafc))
* **render:** stop indenting quotes past the fourth level ([da438cb](https://github.com/kryptamine/postal/commit/da438cbd95255dca795464eca71a217d532d3f05))
* **render:** take a bar's icons from the labels kept ([a934af1](https://github.com/kryptamine/postal/commit/a934af1d4f81b4ecfba14f10dececd75ff69213c))
* **render:** take a large image with no alt for a picture, not a spacer ([eeced35](https://github.com/kryptamine/postal/commit/eeced35bbc0ce0bbc058bdd74114d01de025b7f7))
* **render:** take an outlined cell alone in its row for a button ([1c1ff8e](https://github.com/kryptamine/postal/commit/1c1ff8ecda78fea1467c2f863ae48dd2052c543c))
* **render:** take the desktop layout that shows what the phone one hides ([c495efe](https://github.com/kryptamine/postal/commit/c495efeeb66e4f7349b55f1d7e9ffaf7adac4d15))

## [0.23.0](https://github.com/kryptamine/postal/compare/v0.22.1...v0.23.0) (2026-12-16)


### Features

* **account:** revoke a Google token when its Account is unlinked ([9628d7b](https://github.com/kryptamine/postal/commit/9628d7bedc64237c2ed4b41187cc308ef0160840)), closes [#410](https://github.com/kryptamine/postal/issues/410)


### Bug Fixes

* **nvim:** give stylua the repository's config ([982c779](https://github.com/kryptamine/postal/commit/982c779fb06d3a9d1ede49d45d7aa20e541e1f60))
* **nvim:** wrap the chat in any window that shows it ([70af354](https://github.com/kryptamine/postal/commit/70af354d63a7921f1b7edd1a22e53ead90adc2da))

## [0.22.1](https://github.com/kryptamine/postal/compare/v0.22.0...v0.22.1) (2026-12-15)


### Bug Fixes

* **nvim:** run the smoke check on Neovim 0.10 ([cc6d0c5](https://github.com/kryptamine/postal/commit/cc6d0c54ab3a0810f343ac01bb873a897ecb83d7))
* **nvim:** turn on Markdown Drafts on Neovim 0.10 ([cbc6f8a](https://github.com/kryptamine/postal/commit/cbc6f8aea8650aa11ba62e24914502d957b82458))
* pass clippy on Linux ([e150dce](https://github.com/kryptamine/postal/commit/e150dce65b6d0e6b27fd0ecb1342aaf7fe90c90f))

## [0.22.0](https://github.com/kryptamine/postal/compare/v0.21.0...v0.22.0) (2026-12-14)


### Features

* **demo:** record the tour as a video too ([2230865](https://github.com/kryptamine/postal/commit/223086539885b734acaa1c5454b3a0a2077f5f4b))
* **landing:** drop the postmark from the hero ([2ccad05](https://github.com/kryptamine/postal/commit/2ccad058a1f7fb7acdab0163e91d71da858260a9))
* **landing:** fill the column beside the questions ([0ecc55c](https://github.com/kryptamine/postal/commit/0ecc55c319a4fd043290e791b85071579321e68a))
* **landing:** open on what postal is and a tour of it ([c30725b](https://github.com/kryptamine/postal/commit/c30725b06348dcf5eaf0bce5e61ef0007852d6fc))

## [0.21.0](https://github.com/kryptamine/postal/compare/v0.20.1...v0.21.0) (2026-12-14)


### Features

* **cli:** note the matches a search leaves in Trash and Spam ([876bb1f](https://github.com/kryptamine/postal/commit/876bb1f10478a620eb74847e7663a6ce9e17c742)), closes [#388](https://github.com/kryptamine/postal/issues/388)
* **search:** bring Trash and Spam whole into the Cache ([0ed7202](https://github.com/kryptamine/postal/commit/0ed720256aae9ee973f9bd157228fc48068cbc8f)), closes [#388](https://github.com/kryptamine/postal/issues/388)
* **search:** say in the Preview what the counting row is for ([59716d2](https://github.com/kryptamine/postal/commit/59716d26170d105b6cbb0a84abee36037d3508ad)), closes [#388](https://github.com/kryptamine/postal/issues/388)
* **search:** say what Trash and Spam hold of the matches ([2212cca](https://github.com/kryptamine/postal/commit/2212ccae7445c428d11285b62d3824e501ab1473)), closes [#388](https://github.com/kryptamine/postal/issues/388)


### Bug Fixes

* **render:** count no page-light fill inside a button's label ([a7f6734](https://github.com/kryptamine/postal/commit/a7f6734ea43a48554aab37a64350d4ce70832ebb))
* **render:** draw a legend's square of colour as a square ([0a4adb5](https://github.com/kryptamine/postal/commit/0a4adb535975060e76be6b3ea97ea61a63b65e2d))
* **render:** drop the of after an alt's picture noun ([1b5194b](https://github.com/kryptamine/postal/commit/1b5194bc1d40d1ebbfa913d5c527f510f3723523))
* **render:** end a rowspan at the table's last row ([9df189a](https://github.com/kryptamine/postal/commit/9df189a1b4c09708b08a143900353a0751532d29))
* **render:** join a child's rule with its box's border ([5a73272](https://github.com/kryptamine/postal/commit/5a732721030a308d0ffe9246396912af49d4bf55))
* **render:** keep or cover a glyph wider than two cells whole ([c288a64](https://github.com/kryptamine/postal/commit/c288a64b4950d3e4e5f3d8474f0f634e17dd5ddf))
* **render:** keep the descriptions of a mail told in pictures ([8129dab](https://github.com/kryptamine/postal/commit/8129dabb08d7602a1989376d01cccc3fb97ff4ec))
* **render:** measure mail text as the frame that draws it does ([553bf4a](https://github.com/kryptamine/postal/commit/553bf4a068fb3652d698910bac7aaf963d12dcb3))
* **render:** move a section's frame onto the border round the mail ([dc9efa5](https://github.com/kryptamine/postal/commit/dc9efa5c816274dcb6f8a71a6361bce3857f7676))
* **render:** narrow a column emptied of its pictures ([263ee26](https://github.com/kryptamine/postal/commit/263ee26e22d5187010f9fb5af8bdbd8b7415dbe3))
* **render:** set a float off the text that flows beside it ([98cf3ca](https://github.com/kryptamine/postal/commit/98cf3cadf087e95ebdc6b77370ef356d0aedd2f8))
* **render:** set a swatch off the names on either side ([0281be4](https://github.com/kryptamine/postal/commit/0281be42a45ffc217f055d1bfe1101e120e3f6b1))
* **render:** start a table's border under its caption ([1584267](https://github.com/kryptamine/postal/commit/1584267d561a4ef4930797ef92e714c615034466))
* **search:** leave the Preview empty on the row counting Trash and Spam ([552526a](https://github.com/kryptamine/postal/commit/552526a1a6275a5333d907ba69f6bfcac359cf11)), closes [#388](https://github.com/kryptamine/postal/issues/388)
* **ui:** delete forever a match a Search shows in Trash ([cb762cb](https://github.com/kryptamine/postal/commit/cb762cbf9b018076f90592a0ec0c4326e1e664e5)), closes [#388](https://github.com/kryptamine/postal/issues/388)

## [0.20.1](https://github.com/kryptamine/postal/compare/v0.20.0...v0.20.1) (2026-12-12)


### Bug Fixes

* **imap:** ask again for a body the server did not answer for ([40c7d87](https://github.com/kryptamine/postal/commit/40c7d87326d06c288360bd496e0f83807e2fbffb))
* **imap:** keep a body when its flags are told amid the fetch ([46e2104](https://github.com/kryptamine/postal/commit/46e2104ca6f4ca9193b96f38115635ac4dce65bf))
* **imap:** say a body the server answers nothing for is no longer held ([3763709](https://github.com/kryptamine/postal/commit/3763709f4af9ee95e662f2842a9a540589c0afda))
* **nvim:** open a Message when the plugin is set up before the filetypes ([c3f8398](https://github.com/kryptamine/postal/commit/c3f8398b87c513394ec8a8d51a636614bb9d53a8))
* **sync:** fetch new mail an open counts behind a late UIDNEXT ([6bc936a](https://github.com/kryptamine/postal/commit/6bc936a9ece8726356a4c19fa3dcee7fa92fa385))
* **sync:** number cached rows without trusting UIDNEXT ([17721a5](https://github.com/kryptamine/postal/commit/17721a5c8432d82591e68d79063f6f692040a6a3))

## [0.20.0](https://github.com/kryptamine/postal/compare/v0.19.0...v0.20.0) (2026-12-11)


### Features

* **ui:** install a newer release from the tui and restart on it ([df2164e](https://github.com/kryptamine/postal/commit/df2164ef31b6725ce0900499e97d9787bf3396a4)), closes [#375](https://github.com/kryptamine/postal/issues/375)
* **ui:** name the settings tab for releases Update ([3386527](https://github.com/kryptamine/postal/commit/33865271bd75fd87bf082e54ea09662a96ad3c77)), closes [#375](https://github.com/kryptamine/postal/issues/375)
* **update:** refuse a release unsigned by postal, for good ([1eb4b26](https://github.com/kryptamine/postal/commit/1eb4b26ce25092cc7704861ae1060c3e48337895)), closes [#375](https://github.com/kryptamine/postal/issues/375)


### Bug Fixes

* **cache:** tell a reader the cache is from a newer postal ([53d60aa](https://github.com/kryptamine/postal/commit/53d60aa1e50c81b8abb8581dfab66dc40d009a03)), closes [#375](https://github.com/kryptamine/postal/issues/375)

## [0.19.0](https://github.com/kryptamine/postal/compare/v0.18.2...v0.19.0) (2026-12-10)


### Features

* **ui:** one sync status for every account, then updated just now ([a58d1aa](https://github.com/kryptamine/postal/commit/a58d1aa7f6984226091f43aa29c7a2a0bc291c84)), closes [#359](https://github.com/kryptamine/postal/issues/359)
* **ui:** say updating in the hint line while a resync runs ([d8d9dbf](https://github.com/kryptamine/postal/commit/d8d9dbf442a4f09b3d61d209da6a736e492ff26e))
* **ui:** turn the sync icon while a sync is under way ([89a3b2e](https://github.com/kryptamine/postal/commit/89a3b2edb42f11821835e317f01899facdc356d8)), closes [#361](https://github.com/kryptamine/postal/issues/361)


### Bug Fixes

* **cli:** name one account for a correspondent known alike to two ([889c051](https://github.com/kryptamine/postal/commit/889c0514eed4f716949a1cd8ea0d03caaa2a0c8c)), closes [#337](https://github.com/kryptamine/postal/issues/337)
* **litehtml:** check the bounds of the xml encoding sniff ([aa5708b](https://github.com/kryptamine/postal/commit/aa5708b731d57d436b6f4651869debea6263ed23)), closes [#106](https://github.com/kryptamine/postal/issues/106)
* **litehtml:** clear what cppcheck and flawfinder flag in the vendored code ([9ab549b](https://github.com/kryptamine/postal/commit/9ab549bd1b546075d0dc819670008512c523b3ce)), closes [#106](https://github.com/kryptamine/postal/issues/106)
* **nvim:** name the package to install when an old agent fails ([693dbc1](https://github.com/kryptamine/postal/commit/693dbc16e7ef42c4e3e5878fca2f905c7dec2d8f))
* **nvim:** show the cause an agent gives when it fails to start ([e5e4162](https://github.com/kryptamine/postal/commit/e5e41622ea2ea725aac9c518370ccbd7196a1fc4))
* **sync:** rest the body pass on a spent download quota ([bb914d6](https://github.com/kryptamine/postal/commit/bb914d6ef37c6088f4c61f91010ec856e5e9dc11)), closes [#343](https://github.com/kryptamine/postal/issues/343)
* **ui:** cut an Onboarding row at the box, not past the terminal ([6795c4b](https://github.com/kryptamine/postal/commit/6795c4baa09585df81fa94ddefd7e6f6919782d6)), closes [#338](https://github.com/kryptamine/postal/issues/338)

## [0.18.2](https://github.com/kryptamine/postal/compare/v0.18.1...v0.18.2) (2026-12-02)


### Bug Fixes

* **ui:** close attachment hints when the panes show other Messages ([5321fd0](https://github.com/kryptamine/postal/commit/5321fd0386adde5aeeadb2872fbada3bc9ca5768))

## [0.18.1](https://github.com/kryptamine/postal/compare/v0.18.0...v0.18.1) (2026-12-02)


### Bug Fixes

* **ui:** ask the terminal's size again once the input listens ([4a6becc](https://github.com/kryptamine/postal/commit/4a6becc68645a73157240522aa1a82b2a0114a7a))


### Performance Improvements

* **ui:** keep the terminal's size between frames ([b7f24a3](https://github.com/kryptamine/postal/commit/b7f24a33b8a17925763ac1b804bcd2c519f607b7))

## [0.18.0](https://github.com/kryptamine/postal/compare/v0.17.1...v0.18.0) (2026-12-02)


### Features

* **login:** give the sign-in landing page the brand favicon ([f500652](https://github.com/kryptamine/postal/commit/f500652ff95016371a770578ae1a81dec9a36a44))


### Bug Fixes

* **cache:** learn no alias as a correspondent from rows fetched into sent ([4a83fc6](https://github.com/kryptamine/postal/commit/4a83fc659a0fd6f7da7789c7a49601c6f26ab0af))


### Performance Improvements

* **sync:** fetch every folder's newest page before the long passes ([0987a62](https://github.com/kryptamine/postal/commit/0987a6265de51db0fab3e701ffbb78cee3faeba7))
* **sync:** fetch the newest page of every folder before walking any whole ([eadca47](https://github.com/kryptamine/postal/commit/eadca476fec2df9ce8ae532ca7841ff97893d7c8))
* **sync:** read 100 envelopes a step for correspondents, not 500 ([07b0eef](https://github.com/kryptamine/postal/commit/07b0eef69a2e903c57dc9275adfdded2d59947b7))

## [0.17.1](https://github.com/kryptamine/postal/compare/v0.17.0...v0.17.1) (2026-12-01)


### Bug Fixes

* **cache:** keep the moves of a folder an archive emptied ([41fbb0d](https://github.com/kryptamine/postal/commit/41fbb0def33920f6af79b23b6efbb0978c1da065)), closes [#290](https://github.com/kryptamine/postal/issues/290)
* **cli:** name the release page `postal update` could not reach ([9a76a28](https://github.com/kryptamine/postal/commit/9a76a28757a66b6367304b50621d562dfe3ef21b)), closes [#290](https://github.com/kryptamine/postal/issues/290)
* **cli:** take a shared flag before the command ([acb0049](https://github.com/kryptamine/postal/commit/acb0049493d20184068ee2328f114bc08b961859)), closes [#290](https://github.com/kryptamine/postal/issues/290)
* **drafts:** say a discarded draft is restored when `u` brings it back ([5f56214](https://github.com/kryptamine/postal/commit/5f562144ae79b2253701d3437780bd4d863279e7)), closes [#290](https://github.com/kryptamine/postal/issues/290)
* **imap:** keep the space an encoded word ends with ([c4ac72f](https://github.com/kryptamine/postal/commit/c4ac72f03860abb05891c440b6a75d2efe96e6e2)), closes [#290](https://github.com/kryptamine/postal/issues/290)

## [0.17.0](https://github.com/kryptamine/postal/compare/v0.16.0...v0.17.0) (2026-12-01)


### Features

* **macos:** give Postal.app the app icon ([3e9de4d](https://github.com/kryptamine/postal/commit/3e9de4da60ef8647070d2befe66a291c5c227641))
* **notify:** send notifications from Postal.app on macOS ([c62e9c3](https://github.com/kryptamine/postal/commit/c62e9c3f010f5734f7ccd6b5aefc52af3f127745))

## [0.16.0](https://github.com/kryptamine/postal/compare/v0.15.0...v0.16.0) (2026-11-30)


### Features

* **login:** set the sign-in landing page in the brand ([15f5616](https://github.com/kryptamine/postal/commit/15f5616992eff94b3e2cbe1764dee9dc05f99b96))

## [0.15.0](https://github.com/kryptamine/postal/compare/v0.14.0...v0.15.0) (2026-11-30)


### Features

* **settings:** sign an account in again from the accounts tab ([9395351](https://github.com/kryptamine/postal/commit/93953514ed98b5c2b56f20060923fba3821c13e0)), closes [#305](https://github.com/kryptamine/postal/issues/305)
* **sync:** write a first fetch a page at a time ([2dbc55a](https://github.com/kryptamine/postal/commit/2dbc55a8f98750bd5f79d2149547901b36d6ea1c)), closes [#300](https://github.com/kryptamine/postal/issues/300)


### Bug Fixes

* **preview:** say what a missing body waits on ([851a2a5](https://github.com/kryptamine/postal/commit/851a2a5f661ff3ef4d436624763faf2f85d77712)), closes [#299](https://github.com/kryptamine/postal/issues/299)
* **sync:** leave the Inbox to the first sync in the folder pass ([2ac3078](https://github.com/kryptamine/postal/commit/2ac3078e0d8ca1eb178014c2ab8d5d2bbfcba15e)), closes [#299](https://github.com/kryptamine/postal/issues/299)
* **sync:** say imap is closed when outlook keeps the mailbox shut ([8493350](https://github.com/kryptamine/postal/commit/849335020c4ebcbed7e7a7ae66207cda41e63b2d)), closes [#304](https://github.com/kryptamine/postal/issues/304)

## [0.14.0](https://github.com/kryptamine/postal/compare/v0.13.0...v0.14.0) (2026-11-29)


### Features

* **landing:** mark the site as early alpha ([5d1fca6](https://github.com/kryptamine/postal/commit/5d1fca6b3dbb47fa6e6bff498b0fd2dc04a53817))
* **list:** delete forever from trash ([00571ed](https://github.com/kryptamine/postal/commit/00571ed36a2434438f266be92e3cf4428b70d761)), closes [#106](https://github.com/kryptamine/postal/issues/106)


### Bug Fixes

* **account:** keep postal's directories readable by the owner alone ([a7343ac](https://github.com/kryptamine/postal/commit/a7343acb71a0e27849d4407336cdb19924606c46))
* **onboarding:** say why enter refuses an address or password ([c11402d](https://github.com/kryptamine/postal/commit/c11402d3240363cdc3262bd4252a2f54cea096e4))
* **onboarding:** try a refused sign-in again from its last form ([334b5e4](https://github.com/kryptamine/postal/commit/334b5e43fc3107aa1a3a3db814926e7df8ca93ce))
* **rendered:** draw two touching rules as one ([a415c2d](https://github.com/kryptamine/postal/commit/a415c2d43fb8d81219ad1f3e88f912bf83cadd50))
* **rendered:** keep a box's words off the box beside it ([b7804a2](https://github.com/kryptamine/postal/commit/b7804a2ecba99369fb5833e82f973a39021fe6a4))
* **rendered:** keep a nowrap span whole in a squeezed cell ([5ad9814](https://github.com/kryptamine/postal/commit/5ad98144999feb41729a8ada43be71b10d362e2e))
* **rendered:** name a camel-case icon alt without its picture noun ([23968cf](https://github.com/kryptamine/postal/commit/23968cf23af265d0c886c2f20b51e8bb26768597))
* **rendered:** name a page once for the pictures that link it ([cf41bfd](https://github.com/kryptamine/postal/commit/cf41bfd13d2b649b38acfcc4c6e60cf5326fc23c))

## [0.13.0](https://github.com/kryptamine/postal/compare/v0.12.1...v0.13.0) (2026-11-28)


### Features

* **account:** sign in to microsoft through oauth ([966e806](https://github.com/kryptamine/postal/commit/966e806afd3a091057c588108f8b148922299942)), closes [#281](https://github.com/kryptamine/postal/issues/281)
* **login:** say where to open imap when outlook keeps it closed ([33807be](https://github.com/kryptamine/postal/commit/33807be24481143618432ef0ad770b8129cc43e5)), closes [#281](https://github.com/kryptamine/postal/issues/281)


### Bug Fixes

* **account:** save to the download directory user-dirs.dirs names ([6d1c0a0](https://github.com/kryptamine/postal/commit/6d1c0a004f6f1f95a3c92c7abfbc3da4f7f3f70d)), closes [#284](https://github.com/kryptamine/postal/issues/284)
* **login:** keep the token when the keychain refuses it at sign-in ([25ff192](https://github.com/kryptamine/postal/commit/25ff19236fe3e5aa6a6908664aaeeca12b32ed59)), closes [#286](https://github.com/kryptamine/postal/issues/286)
* **outside:** tell the user when the desktop opener fails ([258ef01](https://github.com/kryptamine/postal/commit/258ef016225f48ccde845fe4dd242853aebfd999)), closes [#285](https://github.com/kryptamine/postal/issues/285)

## [0.12.1](https://github.com/kryptamine/postal/compare/v0.12.0...v0.12.1) (2026-11-28)


### Bug Fixes

* **account:** check and lowercase an account's address once ([abca679](https://github.com/kryptamine/postal/commit/abca67974fbacbaaad528218e934c1b5d207e2ee))
* **cache:** forget an unlinked account's correspondents ([fbdbcb0](https://github.com/kryptamine/postal/commit/fbdbcb0dd17cd458db26cac24733ccfc92072abe))
* **cache:** keep the cache on a failure that is not the disk's ([b1a0902](https://github.com/kryptamine/postal/commit/b1a0902485438b0d09d4b875ea94c4d9cf608bef))
* **config:** write through a link and keep the file's mode ([1b1a549](https://github.com/kryptamine/postal/commit/1b1a549e9667288595ab2d78f3eac76646e1bc8d))
* **imap:** give up on a server that goes silent ([a2b1214](https://github.com/kryptamine/postal/commit/a2b1214c7a886f71f58892747188512acea46ead))
* **outbox:** bound a send and wait it out on every exit ([e6cb5ea](https://github.com/kryptamine/postal/commit/e6cb5eab01eccb20e4dd19eb0e50566580a9e877))
* **outbox:** start the send before reading a takeover ([6880a05](https://github.com/kryptamine/postal/commit/6880a0554af83bcab1c76a7071cca932d97b27f3))
* **outbox:** sync the directory after marking a message sent ([dcaf3ad](https://github.com/kryptamine/postal/commit/dcaf3ad821f3fbb5f8de351409f9903e8f178133))
* **render:** count a word as unfilled so a one-word label is a button ([643619f](https://github.com/kryptamine/postal/commit/643619f128e4b353e5bc8d424e7d250b90f06f29))
* **render:** draw a band of fill with nothing on it as one row ([da86b4f](https://github.com/kryptamine/postal/commit/da86b4fb375170b8520f652399bce27fb656e4d8))
* **render:** drop an alt the words beside it say ([0b5e562](https://github.com/kryptamine/postal/commit/0b5e5621f6a620943771844543dc3947ddd9de60))
* **render:** drop the fill of a badge and keep its mark ([8544e18](https://github.com/kryptamine/postal/commit/8544e18a9d543d2362dcf42426189816df50d28b))
* **render:** drop the spacer rows inside a button ([c3739ac](https://github.com/kryptamine/postal/commit/c3739ac596597b8b068c3e1d342990baf4821ea2))
* **render:** measure a band of fill in cells, not bytes ([007a6c4](https://github.com/kryptamine/postal/commit/007a6c47ba6d918f5cc9c77af262f7b64a50a042))
* **sync:** drop queued changes once a folder has new uids ([ced9746](https://github.com/kryptamine/postal/commit/ced97469514903d99f85cf813ae099a37d52a743))
* **sync:** let a send finish before a wake drops the connection ([4a82d69](https://github.com/kryptamine/postal/commit/4a82d693601b97082abd8f21ac044cabfc1daafd))
* **ui:** edit every typed line through one text field ([78dc3b1](https://github.com/kryptamine/postal/commit/78dc3b10e23fe490d966b7f5ba01f1e63eccc56a))

## [0.12.0](https://github.com/kryptamine/postal/compare/v0.11.0...v0.12.0) (2026-11-28)


### Features

* **landing:** label the browser and postal stills side by side ([f1d25ee](https://github.com/kryptamine/postal/commit/f1d25ee7d71d06e1df03912b479c79eed1ef1f36))
* **landing:** show the keys and commands under also included ([19746f0](https://github.com/kryptamine/postal/commit/19746f046f920552a8126832884d4ce4b7d99d3e))
* **ui:** start each card with its sender's avatar ([a8be4f1](https://github.com/kryptamine/postal/commit/a8be4f11570fa88ef2331a495523317c40d0434e)), closes [#267](https://github.com/kryptamine/postal/issues/267)


### Bug Fixes

* **landing:** lay the html mail points out two by two ([3001e9d](https://github.com/kryptamine/postal/commit/3001e9dbc20550aea524ba559a113628cead8396))
* **landing:** tighten the hero and the header on a phone ([3ffda0a](https://github.com/kryptamine/postal/commit/3ffda0a5b0ecf7ff325633f929d34f5fd298e5bc))
* **ui:** draw the Unread mark as a dot in every look ([a6d3d11](https://github.com/kryptamine/postal/commit/a6d3d1132726575ec330020e7144d73dd559c544)), closes [#267](https://github.com/kryptamine/postal/issues/267)

## [0.11.0](https://github.com/kryptamine/postal/compare/v0.10.0...v0.11.0) (2026-11-27)


### Features

* **preview:** name hidden attachments' hint keys ([2b83e7e](https://github.com/kryptamine/postal/commit/2b83e7e2cb6761848fa09f066b43a6483ce58897))
* **render:** print a laid-out grid as text ([2500e78](https://github.com/kryptamine/postal/commit/2500e78a879b79714dd53be2059b2707c54c977f))
* **ui:** fit popups and the hint line to narrow terminals ([2a3b1c8](https://github.com/kryptamine/postal/commit/2a3b1c8965c8adf5b9f3ea1381757d1dffbb3be9))


### Bug Fixes

* **mail:** answer one-shots lost with their connection as offline ([23b52a2](https://github.com/kryptamine/postal/commit/23b52a288fc5e76ae827c10f1cc4feb249e14a3b))
* **mail:** ask again for an awaited fetch only on its own reconnect ([88f8e34](https://github.com/kryptamine/postal/commit/88f8e347a1721b5ddb90865bdce8a6b982afe1e0))
* **nvim:** convert a bare Quote as compose::markdown does ([7a5ba9a](https://github.com/kryptamine/postal/commit/7a5ba9a80333095e4ddf4a661007444611e8cff3))
* **nvim:** read a two-line attribution as the renderer does ([13fcf5e](https://github.com/kryptamine/postal/commit/13fcf5ec2f02d49de8a31a35eaf521b334eb10f3))
* **preview:** put a link's label in the blank before it ([747b8aa](https://github.com/kryptamine/postal/commit/747b8aa4d46bc1d129fe59942045e0a68f511acc))
* **ui:** cut pane titles and menu rows to fit ([8382626](https://github.com/kryptamine/postal/commit/83826260142e1208844b33577536c51004bbeb39))
* **ui:** lay out a Draft's newest HTML first ([c1ab596](https://github.com/kryptamine/postal/commit/c1ab596ce7e44d1de8102ff6c112dc665bb2b660))
* **ui:** tell the render queue of a selection only when not rendered ([65f6eeb](https://github.com/kryptamine/postal/commit/65f6eebad26fe21480308ee84862484131cf63b0))


### Performance Improvements

* **ui:** render the selected preview ahead of those scrolled past ([67c9c86](https://github.com/kryptamine/postal/commit/67c9c8652fca70ae1c2252e7e4a835b69b4a70c1)), closes [#249](https://github.com/kryptamine/postal/issues/249)

## [0.10.0](https://github.com/kryptamine/postal/compare/v0.9.0...v0.10.0) (2026-11-26)


### Features

* **rendered:** improve preheaders, borders, links, text and emoji ([8e98a90](https://github.com/kryptamine/postal/commit/8e98a90abd6a2773c5b53ee3d3ad106db24de94a))


### Bug Fixes

* **rendered:** collapse empty zero-height bordered blocks into rules ([433cbf2](https://github.com/kryptamine/postal/commit/433cbf253f68d14a65c8944f460ad51ed41e048c))
* **rendered:** collapse transparent wrapper height around buttons ([bef627b](https://github.com/kryptamine/postal/commit/bef627babd8e3fa4bf21c5c958b3d7611492ebb2))
* **rendered:** underline only single-row inline ink links ([0437016](https://github.com/kryptamine/postal/commit/043701654e56efcda8e6d202ff32a7c6b83a2018))

## [0.9.0](https://github.com/kryptamine/postal/compare/v0.8.0...v0.9.0) (2026-11-26)


### Features

* **landing:** show undo send, invitations, B, ^r, mailto and markdown ([d7b407d](https://github.com/kryptamine/postal/commit/d7b407d18359dccd6a8c41503aa9fb4425d97337))
* **nvim:** let the chat go on while an agent's edit is reviewed ([79affd3](https://github.com/kryptamine/postal/commit/79affd3b396202392a4436a2b4e907a6808fe2cb))
* **nvim:** write a Draft in the language of its correspondence ([4f423e5](https://github.com/kryptamine/postal/commit/4f423e5de2fec3797be33579be239179caeaaeb6))


### Performance Improvements

* **account:** read macOS Contacts in a process of their own ([35bed83](https://github.com/kryptamine/postal/commit/35bed8395e26641e26808fefa9bfcc5341f108a8)), closes [#233](https://github.com/kryptamine/postal/issues/233)
* **render:** make one litehtml element of a run of spaces ([b98aea6](https://github.com/kryptamine/postal/commit/b98aea697920d54fe77b889e17450e88d52dc669)), closes [#233](https://github.com/kryptamine/postal/issues/233)

## [0.8.0](https://github.com/kryptamine/postal/compare/v0.7.0...v0.8.0) (2026-11-26)


### Features

* **nvim:** diagnose a Draft to nobody or with no Subject ([871c939](https://github.com/kryptamine/postal/commit/871c9399634f5bb523d40a4f27c0a0a2fc8c92af))
* **ui:** open a Message in the browser with B ([2dfb2ce](https://github.com/kryptamine/postal/commit/2dfb2ce6915dd5c7525d17fcbfe6c0dbe7e75b44)), closes [#228](https://github.com/kryptamine/postal/issues/228)


### Bug Fixes

* **nvim:** fold a reply's Quote before its first draw ([bcb0db3](https://github.com/kryptamine/postal/commit/bcb0db32185e9bb295ba90656c0098153e9b0329))

## [0.7.0](https://github.com/kryptamine/postal/compare/v0.6.0...v0.7.0) (2026-11-25)


### Features

* **nvim:** send a Draft from the editor with :PostalSend ([17180e9](https://github.com/kryptamine/postal/commit/17180e936be366352eac9e2893d377ba881633af)), closes [#218](https://github.com/kryptamine/postal/issues/218)
* **ui:** unfold a Message that joins the open Thread, marked new ([2ef4111](https://github.com/kryptamine/postal/commit/2ef4111e6264c5e63ad1cd696cac908b35ee5eb5)), closes [#222](https://github.com/kryptamine/postal/issues/222)


### Bug Fixes

* **cli:** show the text of a plain part that carries HTML ([a66bb28](https://github.com/kryptamine/postal/commit/a66bb2868a94071a05b43488e5da42c549896ae2))
* **imap:** cut a Snippet without the HTML a plain part carries ([b32a062](https://github.com/kryptamine/postal/commit/b32a062dee46cb9aa67c492a2bd7b840d84d8fba))
* **imap:** show a Message IDLE brings in once its Snippet is cut ([9a4d59d](https://github.com/kryptamine/postal/commit/9a4d59d66e70217ab5fee7e76b4cba0dc7dab639)), closes [#222](https://github.com/kryptamine/postal/issues/222)
* **ui:** close a Draft's preview with q or Esc, discard it with d ([b0479d2](https://github.com/kryptamine/postal/commit/b0479d2f3f4b89e8778d839bd446ea8557ef6f1e))

## [0.6.0](https://github.com/kryptamine/postal/compare/v0.5.0...v0.6.0) (2026-11-25)


### Features

* **cli:** register postal as the mailto: handler ([0341a0e](https://github.com/kryptamine/postal/commit/0341a0e016839a5d730b45a2e1a41848d94a71cf)), closes [#190](https://github.com/kryptamine/postal/issues/190)
* **cli:** show the Thread of a Message file with thread show --message ([3ae5f69](https://github.com/kryptamine/postal/commit/3ae5f69b6bbd1ca4f5bddb67c8e9c3b324f755ce)), closes [#181](https://github.com/kryptamine/postal/issues/181)
* **cli:** sync a Folder from the CLI and MCP with no TUI open ([d49ad32](https://github.com/kryptamine/postal/commit/d49ad32e4bd4f5e17158f375aaa5340af6d6669f)), closes [#184](https://github.com/kryptamine/postal/issues/184) [#69](https://github.com/kryptamine/postal/issues/69)
* **compose:** open a Draft from a mailto: link ([3b022c0](https://github.com/kryptamine/postal/commit/3b022c0f227131718f4740b0ec0eaf39d2496fac)), closes [#189](https://github.com/kryptamine/postal/issues/189)
* **compose:** send a Markdown Draft's HTML beside its text ([0c33304](https://github.com/kryptamine/postal/commit/0c3330480fdb35647462b0b0534a1a221bd7499c)), closes [#197](https://github.com/kryptamine/postal/issues/197)
* **contacts:** read macOS Contacts as a source of Correspondents ([8c11913](https://github.com/kryptamine/postal/commit/8c11913e8639682f0cfe7c2bc0b7594d62d874e1)), closes [#191](https://github.com/kryptamine/postal/issues/191)
* **nvim:** add a Correspondent to a Draft with :PostalContacts ([19f5fc6](https://github.com/kryptamine/postal/commit/19f5fc6174f04795f498a022766489e5a66860fd)), closes [#181](https://github.com/kryptamine/postal/issues/181)
* **nvim:** bring back what was sent to an agent with &lt;C-p&gt; and &lt;C-n&gt; ([307e77c](https://github.com/kryptamine/postal/commit/307e77c2b629bbc1b5d22182890dd71f39aa4be6)), closes [#181](https://github.com/kryptamine/postal/issues/181)
* **nvim:** diagnose a Draft's To: and Cc: as they are written ([5ecca3a](https://github.com/kryptamine/postal/commit/5ecca3a98d2135fa388797321c9047422733d4cf)), closes [#181](https://github.com/kryptamine/postal/issues/181)
* **nvim:** fold the Quote a Draft or a Message ends in ([00d743a](https://github.com/kryptamine/postal/commit/00d743a7c6cd91124998c4bdc6b6ddcc1fb8c900)), closes [#181](https://github.com/kryptamine/postal/issues/181)
* **nvim:** hand the agent a Message's Thread with the Message ([8e683ad](https://github.com/kryptamine/postal/commit/8e683add52b864c2dcd980735cd7434e82f4914b)), closes [#181](https://github.com/kryptamine/postal/issues/181)
* **nvim:** keep a typed paragraph on one line, and spell check on ask ([539fe21](https://github.com/kryptamine/postal/commit/539fe21a87761848316de02845fdf783632f7be8)), closes [#181](https://github.com/kryptamine/postal/issues/181)
* **nvim:** let setup() map each key of the pane and the review ([20962ba](https://github.com/kryptamine/postal/commit/20962ba4e715145c0551cbfb52b642fe32153e4c))
* **nvim:** open a Message's link from its [n] marker with gx ([ded8310](https://github.com/kryptamine/postal/commit/ded8310093f8c593906c7abc2003d9553e7e3789)), closes [#181](https://github.com/kryptamine/postal/issues/181)
* **nvim:** parse a Markdown Draft's body as Markdown ([4af579c](https://github.com/kryptamine/postal/commit/4af579caeb5ef30f06b8794895422749c3bdf816)), closes [#197](https://github.com/kryptamine/postal/issues/197)
* **nvim:** send a prompt set up by name with :PostalAgent &lt;name&gt; ([ab55ad1](https://github.com/kryptamine/postal/commit/ab55ad1c9835ef6bcfc5d37ddec28d886c2c62de)), closes [#181](https://github.com/kryptamine/postal/issues/181)
* **nvim:** show each Attach: file's size and open it with gf ([d5402ac](https://github.com/kryptamine/postal/commit/d5402ac5c246ac48e86abe7a2195add272114de0))
* **nvim:** tell in checkhealth a postal of another release than the plugin ([aaeeb77](https://github.com/kryptamine/postal/commit/aaeeb77363c0607bc77e58bd7f9df57ed7e97a48)), closes [#181](https://github.com/kryptamine/postal/issues/181)
* **nvim:** warn of an attachment the body mentions and nothing attaches ([451338d](https://github.com/kryptamine/postal/commit/451338d9ddccfde22f7c086fc42f73c3c1584bfc)), closes [#181](https://github.com/kryptamine/postal/issues/181)
* **preview:** show a meeting invitation as a card ([d77402d](https://github.com/kryptamine/postal/commit/d77402d822d18a3c96453a7de622e89bdffd50e0)), closes [#196](https://github.com/kryptamine/postal/issues/196)
* **send:** hold a Send for a few seconds so u can take it back ([9229243](https://github.com/kryptamine/postal/commit/9229243939950527cbd198f8488e952d1b99c785)), closes [#195](https://github.com/kryptamine/postal/issues/195)
* **ui:** fetch new mail now with ^r ([39062c4](https://github.com/kryptamine/postal/commit/39062c4cee078c479ba57e12c5b0ca0ac97b1e41))
* **ui:** take the session over from a TUI open in another terminal ([0335c2a](https://github.com/kryptamine/postal/commit/0335c2a22cd4921f946ba867d066ff958217bff4)), closes [#201](https://github.com/kryptamine/postal/issues/201)


### Bug Fixes

* **cli:** keep the sync lock beside the Outbox it guards ([0d3cd9c](https://github.com/kryptamine/postal/commit/0d3cd9c769be94b41fc8e1ddecab8ed5e14c91cf)), closes [#201](https://github.com/kryptamine/postal/issues/201)
* **imap:** number a refused page of older Messages again ([2afb729](https://github.com/kryptamine/postal/commit/2afb72990ee4a264ad5352611753df1069131a7e))
* **imap:** read UID FETCH, STORE and SEARCH by hand ([a6e17b7](https://github.com/kryptamine/postal/commit/a6e17b79a2698710fa3373d79fe986d8d3f1b3b1)), closes [#213](https://github.com/kryptamine/postal/issues/213)
* **imap:** reconnect after any failure but a refused Account ([27865e6](https://github.com/kryptamine/postal/commit/27865e6889c95434a345ca60dfdfca82290c0c13))
* **imap:** resync a cached Folder once a move lands in it ([30f0e44](https://github.com/kryptamine/postal/commit/30f0e448a4b1a70d1e70a9036241d213490c2c3d))
* **imap:** take in the flag changes a STORE's answer carries ([6c74c42](https://github.com/kryptamine/postal/commit/6c74c42f113518b0d66083052732d54fbacf8c3d))
* **rendered:** centre a narrow block under an inherited align=center ([fe2e9f5](https://github.com/kryptamine/postal/commit/fe2e9f58a8d5c00ca6f9f405e68ce88b32ebaa8d))
* **ui:** keep the render thread alive through a panic on one mail ([358a580](https://github.com/kryptamine/postal/commit/358a5803817373fabd74a2fea961cb941935bcb5))
* **ui:** toast a cache error in answer to an event instead of exiting ([7fb9807](https://github.com/kryptamine/postal/commit/7fb980716e5c986d754b365adc6ecb8d15adc6ab))

## [0.5.0](https://github.com/kryptamine/postal/compare/v0.4.0...v0.5.0) (2026-11-24)


### Features

* **landing:** add a not-found page kept out of the index ([5c45c65](https://github.com/kryptamine/postal/commit/5c45c650d53f9c2330ba03f9a6c976629963ffbd))
* **landing:** add robots.txt and a sitemap ([046357b](https://github.com/kryptamine/postal/commit/046357bb18fd80c950dd533641f3c7902c0a0e85))
* **landing:** name what postal is in the title, h1 and json-ld ([57ee7d6](https://github.com/kryptamine/postal/commit/57ee7d6ca68c029f85abdcd3865028a381e1a147))


### Performance Improvements

* **cache:** check the whole cache only after a session that broke off ([54ef895](https://github.com/kryptamine/postal/commit/54ef8956780f60b12d388ba52506b8518b4a970d))
* **oauth:** buy the access token on the first connection, not at start ([a344723](https://github.com/kryptamine/postal/commit/a3447238b38fa8acb39616f8cfc5d904ab0defe7))

## [0.4.0](https://github.com/kryptamine/postal/compare/v0.3.0...v0.4.0) (2026-11-24)


### Features

* **cli:** draw the solid red stamp in the help lockup ([30ff85c](https://github.com/kryptamine/postal/commit/30ff85c2130392b68cffd19a52294a4195f94ca5))
* **cli:** open the top-level help with the terminal lockup ([5993db9](https://github.com/kryptamine/postal/commit/5993db99aa1848ee14340715e5e2fbf96e21a496))
* **cli:** sign a local install with the developer id when present ([0559db3](https://github.com/kryptamine/postal/commit/0559db310ba3bd1096a66e8e6aaefe748b87c29e))
* **landing:** put the install command in the hero and name the problem ([6911140](https://github.com/kryptamine/postal/commit/691114064ac983b33dda6f7fe55393a9c58c743f))
* **landing:** show Search operators, Settings, Picks, mcp and update ([cddf93c](https://github.com/kryptamine/postal/commit/cddf93caaef30d8ececb253a3a7c39079968f7ad)), closes [#171](https://github.com/kryptamine/postal/issues/171)
* **list:** pick several Threads with J and K and act on them at once ([60718a9](https://github.com/kryptamine/postal/commit/60718a9330f67bec200a1bb6bea7f5647e80317c)), closes [#160](https://github.com/kryptamine/postal/issues/160)
* **mcp:** serve the cache read-only to agents as mcp tools ([d620896](https://github.com/kryptamine/postal/commit/d62089619e5a87d388022b621f71f002674edfbd)), closes [#144](https://github.com/kryptamine/postal/issues/144)
* **release:** attest the build provenance of every archive ([2ebe590](https://github.com/kryptamine/postal/commit/2ebe5902670a5bb7241cdbb59cf26d5a409f4311)), closes [#139](https://github.com/kryptamine/postal/issues/139)
* **release:** publish a release only once its binaries are attached ([a298545](https://github.com/kryptamine/postal/commit/a298545602f9dfb26054c62297cd47bf9ad64840)), closes [#139](https://github.com/kryptamine/postal/issues/139)
* **search:** download every Folder whole and count what is left ([19917f4](https://github.com/kryptamine/postal/commit/19917f432232fb59d7ee82ff90c0f74fdbf1ded3)), closes [#157](https://github.com/kryptamine/postal/issues/157)
* **search:** index the body of every cached Message ([970a8ab](https://github.com/kryptamine/postal/commit/970a8ab484b2318b681ca4e2dc2f03a425089908)), closes [#157](https://github.com/kryptamine/postal/issues/157)
* **search:** show the search index as a share of every Message ([9c4eaf9](https://github.com/kryptamine/postal/commit/9c4eaf901cb0df6bc73dba2220b963cbfc170e67)), closes [#157](https://github.com/kryptamine/postal/issues/157)
* **search:** take operators in the Query and complete them ([c2ae6cf](https://github.com/kryptamine/postal/commit/c2ae6cf12d3c4f5e7cc5cf896a2e7e9a4d38be1f)), closes [#156](https://github.com/kryptamine/postal/issues/156)
* **ui:** cap the height of the help and folder popups and scroll them ([a9352d1](https://github.com/kryptamine/postal/commit/a9352d1c71d49ab7c9ac8d224a65ed61986bd384))
* **ui:** mark the selected Folder in the picker in yellow ([f918182](https://github.com/kryptamine/postal/commit/f9181820e6254653cede2ce0af8874ff81b1c3de)), closes [#165](https://github.com/kryptamine/postal/issues/165)
* **ui:** mark the Settings tab and row in the terminal's yellow ([9aac2f9](https://github.com/kryptamine/postal/commit/9aac2f98a643073f1b5fbe34ae02b5823a9ae459)), closes [#165](https://github.com/kryptamine/postal/issues/165)
* **ui:** scroll the help popup and filter it with / ([9e13e4b](https://github.com/kryptamine/postal/commit/9e13e4b3fb92133ca30d2d07822fd6bbd31bc7b1)), closes [#161](https://github.com/kryptamine/postal/issues/161)
* **ui:** show each Folder's total beside its Unread count ([0e2807f](https://github.com/kryptamine/postal/commit/0e2807f206f45a46619394a02edbb97d42b92fc0)), closes [#164](https://github.com/kryptamine/postal/issues/164)
* **ui:** split Settings into tabs with a hint per setting ([a129976](https://github.com/kryptamine/postal/commit/a1299760d47e3110a497f49aa541f8949fd9f51a)), closes [#165](https://github.com/kryptamine/postal/issues/165)


### Bug Fixes

* **cache:** keep the Picker's total apart from the resync's count ([1b8fb5a](https://github.com/kryptamine/postal/commit/1b8fb5a9552e27dcd2a83b1b6a6c8234baaabd46)), closes [#164](https://github.com/kryptamine/postal/issues/164)
* **cli:** show and take folder names as people read them ([bbdaf6b](https://github.com/kryptamine/postal/commit/bbdaf6b34e44bd499f0134ae8b06afe11d47363f))
* **install:** warn when another postal comes first on path ([6b6d1c5](https://github.com/kryptamine/postal/commit/6b6d1c54ffc14f06d805e3281c6edb1348c8adac))
* **landing:** load the hero still at once and size Copy for a finger ([7018cfc](https://github.com/kryptamine/postal/commit/7018cfcc17ad0107b0ceddb9ef69a98056ca3d0d))
* **release:** build and verify the archives only for a release ([185d171](https://github.com/kryptamine/postal/commit/185d171170f70796b702332d20aade2076590b8b))
* **release:** build macos on intel runners, finish a release by hand ([8f953df](https://github.com/kryptamine/postal/commit/8f953dfcd92df53b152c0df12a215d83bda81554))
* **release:** time out a build after 30 minutes ([a70f608](https://github.com/kryptamine/postal/commit/a70f6081d9146f6255be224517dd6a9e717a8fa2))
* **ui:** offer d unlink only on the Settings tab that unlinks ([6faf4ee](https://github.com/kryptamine/postal/commit/6faf4eeac0e2c0295e831b1b5b8a9cf142ce6726))
* **ui:** set the Settings title into the popup's border ([8f4e58b](https://github.com/kryptamine/postal/commit/8f4e58b232803455e0f91d47428274e88e12a3a6))

## [0.3.0](https://github.com/kryptamine/postal/compare/v0.2.0...v0.3.0) (2026-11-23)


### Features

* **cli:** print the release with --version ([3368abf](https://github.com/kryptamine/postal/commit/3368abf3712f21b26166add5196d85224b4eacf9))
* **cli:** replace the binary with the latest release on update ([bb63a55](https://github.com/kryptamine/postal/commit/bb63a5590e1b3711d874283eb83ef5502b2260b0)), closes [#135](https://github.com/kryptamine/postal/issues/135)
* **release:** link libstdc++ statically on linux ([e79c415](https://github.com/kryptamine/postal/commit/e79c41550a22310957f2cd098916eb54110c3894)), closes [#116](https://github.com/kryptamine/postal/issues/116)
* **release:** run each archive on a clean runner before publishing ([bfe455f](https://github.com/kryptamine/postal/commit/bfe455fdae63bf9e2e675ce3319071b8f15a1306)), closes [#116](https://github.com/kryptamine/postal/issues/116)
* **release:** sign and notarize the macos binaries ([e81bad0](https://github.com/kryptamine/postal/commit/e81bad072b031652566620067aff28ba9da867fa)), closes [#116](https://github.com/kryptamine/postal/issues/116)


### Bug Fixes

* **cli:** give the editor and thread show lf line ends ([5bdbffe](https://github.com/kryptamine/postal/commit/5bdbffe59e26386b1a9bebcc37f567a362fdd0c8))
* **release:** link libgcc.a after the static libstdc++ ([44849f4](https://github.com/kryptamine/postal/commit/44849f40a7f2f759f5633ce40080e0a4a5b38844)), closes [#116](https://github.com/kryptamine/postal/issues/116)

## [0.2.0](https://github.com/kryptamine/postal/compare/v0.1.0...v0.2.0) (2026-11-23)


### ⚠ BREAKING CHANGES

* **nvim:** the plugin is no longer copied to ~/.local/share/postal/nvim; install it with a plugin manager instead.

### Features

* **landing:** copy the install command with one click ([ca2a0d4](https://github.com/kryptamine/postal/commit/ca2a0d4b299c511f5bdb29396056fff012660f5c))
* **nvim:** install the plugin through a plugin manager ([5832545](https://github.com/kryptamine/postal/commit/5832545cdc328d4de2e19de59076a1bec84fc627)), closes [#127](https://github.com/kryptamine/postal/issues/127)


### Bug Fixes

* **landing:** keep the space before a link that starts a line ([7ab4600](https://github.com/kryptamine/postal/commit/7ab4600127dbb4dd7824d1e8fc7079eca912d106))

## 0.1.0 (2026-11-23)


### Features

* **landing:** deploy the site to GitHub Pages ([f9cb273](https://github.com/kryptamine/postal/commit/f9cb273caf0b725255923ab83218c59ce983a710)), closes [#107](https://github.com/kryptamine/postal/issues/107)
* **release:** ship prebuilt binaries and an install script ([8fd2f32](https://github.com/kryptamine/postal/commit/8fd2f32c881ab5bf579eb701bbd9fbc1522eaa8e)), closes [#108](https://github.com/kryptamine/postal/issues/108)


### Bug Fixes

* **imap:** send without Nagle's delay ([ac37701](https://github.com/kryptamine/postal/commit/ac37701101eec422c65eaa7dcd36761c80dd39dc))
* satisfy the lints of clippy 1.100 ([0b221d0](https://github.com/kryptamine/postal/commit/0b221d08bae4b53333d6a78a313c6664afe48734))
* **ui:** keep a key typed while the session reloads ([69e90d8](https://github.com/kryptamine/postal/commit/69e90d848717b1bd4654d18eb6da8453663e1a07))


### Performance Improvements

* **ci:** skip the rust jobs when no rust input changed ([9053295](https://github.com/kryptamine/postal/commit/90532958d0d8015c8ec8d01b5cad0431671a29ac))
