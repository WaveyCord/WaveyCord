# Third-party code

All binary discovery, analysis, and hooking (`src/engine`), as well as HTTP
request handling (`src/api/http`), are Waveycord's own; Waveycord no longer
depends on the `phoenix-hook` or `phoenix-sigs` crates.

Native runtime bindings in `src/ui`, `src/patches/settings.rs`, and
`src/api/{messages,menus,modal,flux}.rs` were originally adapted from
[sunbird-tools/sunbird](https://github.com/sunbird-tools/sunbird)
(`bce75ed94b862a1ddd5fa1db0b7343bd4e681302`, EUPL-1.2) — specifically its
`gpui.rs`, `settings.rs`, `accessories.rs`, `context_menu.rs`, `message.rs`,
`message_toolbar.rs`, `modal.rs`, `redraw.rs`, `discord.rs`, `observers.rs`,
and `gateway_send.rs` — and subsequently switched onto Waveycord's own engine on
December 24, 2026.

Copyright in those adapted bindings remains with the respective Sunbird
contributors. The original EUPL terms are reproduced in `LICENSES/EUPL-1.2.txt`.
Waveycord as a combined work is distributed under GPL-3.0-only, retaining the
repository's license and using the EUPL-1.2 compatibility clause for GPLv3.
No Sunbird plugins, network proxy, or account staff-flag impersonation are enabled
by Waveycord. `src/api/http` sends requests with Discord's own request function, as the
signed-in account. It keeps no copy of Discord's requests or of the account's token.

The plugin list in `src/plugins` takes the names and descriptions of its plugins from [Vencord](https://github.com/Vendicated/Vencord), Copyright (c)
Vendicated and contributors, GPL-3.0-or-later. Except for Translate, ReviewDB
and the colors in MessageLogger's stylesheets, none of their code is included:
the plugins that work are written natively, and the others are not written yet.
Translate is ported from Vencord's plugin and from
[Equicord#1453](https://github.com/Equicord/Equicord/pull/1453), both
GPL-3.0-or-later: its language lists (Copyright (c) Vendicated and contributors) and the
prompts for AI models are theirs. ClearURLs uses the rules that the ClearURLs project
publishes.
ReviewDB's requests, rules and wording in `src/plugins/review_db` are ported from Vencord's
plugin (Copyright (c) Vendicated and contributors, GPL-3.0-or-later).
The icons in `src/api/icons/shapes` are the shapes of Vencord's own.
The layout of the plugin page is modelled on Vencord's Plugins page.

## Authors of the original plugins

WaveyCord's versions are its own: made by Claude Opus 5.6, maintained by Wavy. The
designs they follow are the work of:

| Plugin | Original authors |
| --- | --- |
| AccountPanelServerProfile | Nuckyz, Relitrix |
| AddAttachments | Lumap |
| AlwaysExpandRoles | Chloe |
| AlwaysTrust | zt, trey |
| AnonymiseFileNames | fawn |
| AutoDNDWhilePlaying | thororen |
| BetterFolders | Juby210, AutumnVN, Nuckyz |
| BetterGifAltText | V |
| BetterGifPicker | Samwich |
| BetterRoleContext | V, goodbee, NightmareSan |
| BetterRoleDot | V, AutumnVN |
| BetterSearch | theo |
| BetterSessions | amia |
| BetterSettings | Kyuuhachi |
| BetterUploadButton | fawn, V |
| BetterYouTubeEmbeds | coolelectronics, lillith <3, V |
| BiggerStreamPreview | phil |
| BlurNSFW | V |
| CharacterCounter | thororen, creations |
| ClearURLs | adryd, thororen |
| ClientTheme | Nuckyz |
| ColorSighted | lewisakura |
| CopyEmojiMarkdown | Happy enderman, Vishnya |
| CopyFileContents | Obsidian, Nuckyz |
| CoreUtils | Megumin, V, Nickyux, BanTheNons, Nuckyz |
| CrashHandler | Nuckyz |
| CustomCommands | V, Luny |
| CustomIdle | newwares |
| CustomRPC | Captain, AutumnVN, nin0dev, c0nnorgg |
| Dearrow | V |
| Decor | Fiery |
| DirectFileDownload | I'm not playing in real life |
| DisableCallIdle | Nuckyz |
| DontRoundMyTimestamps | Lexi |
| EditUsers | V |
| ExpressionManager | V, Nuckyz, Amelia, sadan |
| F8Break | lewisakura |
| FakeNitro | ArjixWasTaken, D3SOX, V, fawn, Captain, Nuckyz, AutumnVN, sadan |
| FakeProfileThemes | Alyxia Sother, Remty |
| FavoriteEmojiFirst | Syncxv, V |
| FixCodeblockGap | Grzesiek11 |
| FixImagesQuality | Nuckyz, V |
| FixSpotifyEmbeds | V |
| ForceOwnerCrown | D3SOX, Nickyux |
| FriendInvites | afn, Dziurwa |
| FullSearchContext | V, Syncxv |
| GameActivityToggle | Nuckyz, RuukuLada |
| GifPaste | V |
| GreetStickerPicker | V |
| HideMedia | V, c0nnorgg |
| IgnoreActivities | Nuckyz, Cookie |
| iLoveSpam | botato, nyako |
| ImageLink | Kyuuhachi, Sqaaakoi |
| ImplicitRelationships | Dolfies |
| IrcColors | Grzesiek11, jamesbt365 |
| JumpToTop | Kaerion |
| KeepCurrentChannel | Nuckyz |
| LoadingQuotes | V, KraXen72, UlyssesZhan |
| MemberCount | V, Commandtechno, Apexo |
| MentionAvatars | V, SerStars |
| MessageClickActions | V |
| MessageLatency | arHSM |
| MessageLinkEmbeds | sunnie, V, RyanCaoDev |
| MessageLogger | rushii, V, AutumnVN, Nickyux, Kyuuhachi, sadan, f3tch |
| MoreQuickReactions | i am me |
| MusicRichPresence | rini, V, angelcube, RuiNtD, blahaj.zip, archer_uwu |
| MutedServersActivityBadge | NiNoX |
| MutualGroupDMs | amia |
| NewGuildSettings | Glitchy, Nuckyz, carince, Mopi, GabiRP |
| NoBlockedMessages | rushii, Samu, jamesbt365 |
| NoDevtoolsWarning | V |
| NoF1 | Cynosphere |
| NoMaskedUrlPaste | CatNoir |
| NoMiddleClickPaste | Darxoon |
| NoMosaic | AutumnVN |
| NoOnboardingDelay | nekohaxx |
| NoPendingCount | amia |
| NoProfileThemes | TheKodeToad |
| NoReplyMention | DustyAngel47, rae, pylix, outfoxxed |
| NoServerEmojis | UlyssesZhan |
| NoSystemBadge | rushii |
| NotificationVolume | philipbry |
| NoTrack | Cynosphere, V, Nuckyz, arrow, Cramber |
| NoTypingAnimation | AutumnVN |
| NoUnblockToJump | rini |
| oneko | V, adryd |
| OnePingPerDM | ProffDea |
| OpenInApp | V, Chloe |
| OverrideForumDefaults | Inbestigator |
| PauseInvitesForever | Dolfies, amia |
| PermissionFreeWill | lewisakura |
| PermissionsViewer | Nuckyz, V |
| petpet | V, u32 |
| PictureInPicture | Lumap |
| PinDMs | V, Syncxv |
| PlainFolderIcon | botato |
| PlatformIndicators | kemo, sunnie, Nuckyz, V |
| PreviewMessage | Syncxv |
| QuickMention | kemo |
| QuickReply | fawn, V, pylix |
| ReactErrorDecoder | Cynosphere, maisy |
| ReadAllNotificationsButton | kemo |
| RelationshipNotifier | nick |
| ReplaceGoogleSearch | Moxxie, Ethan |
| ReplyTimestamp | Kyuuhachi |
| RevealAllSpoilers | whqwert |
| ReverseImageSearch | V, Nuckyz |
| ReviewDB | mantikafasi, V |
| RoleColorEverywhere | King Fish, lewisakura, AutumnVN, Kyuuhachi, jamesbt365 |
| SecretRingToneEnabler | Andrew-DLO, Fiery, RamziAH |
| SendTimestamps | V, \\\\\\\\GGTyler\\\\\\\\, Grzesiek11 |
| ServerInfo | V, Nuckyz |
| ServerListIndicators | rini |
| ShikiCodeblocks | Vap0r1ze |
| ShowAllMessageButtons | Nuckyz |
| ShowConnections | TheKodeToad |
| ShowHiddenChannels | BigDuck, Average React Enjoyer, D3SOX, V, Nuckyz, Nickyux, rini |
| ShowHiddenThings | Dolfies |
| ShowMeYourName | rini, TheKodeToad, rae |
| ShowTimeoutDuration | V, Sqaaakoi |
| SilentMessageToggle | Nuckyz, CatNoir |
| SilentTyping | V, rini, Im_Banana |
| SortFriendRequests | Megumin |
| SpotifyControls | V, afn, KraXen72, Av32000, nin0dev |
| SpotifyCrack | Cynosphere, Nuckyz |
| SpotifyShareCommands | katlyn |
| StartupTimings | Megumin |
| StickerPaste | Im_Banana |
| StreamerModeOnStream | icedmarina |
| SuperReactionTweaks | Fiery, ant0n |
| TextReplace | AutumnVN, TheKodeToad |
| ThemeAttributes | V, BoardTM |
| Translate | V, AshtonMemer, koish1, HappyEnderman |
| TypingIndicator | Nuckyz, fawn, Sqaaakoi |
| TypingTweaks | zt, sadan |
| Unindent | V |
| UnlockedAvatarZoom | nakoyasha |
| UnsuppressEmbeds | rad, HypedDomi |
| UserMessagesPronouns | Tyman, TheKodeToad, V, Elvyra |
| UserVoiceShow | Nuckyz, LordElias |
| USRBG | AutumnVN, katlyn, pylix, TheKodeToad |
| ValidReply | newwares |
| ValidUser | V, Dolfies |
| VcNarrator | V |
| VencordToolbox | V, AutumnVN |
| ViewIcons | V, TheKodeToad, Nuckyz, verticalsync. |
| ViewRaw | King Fish, V, rad, lillith <3 |
| VoiceChatDoubleClick | V, D3SOX |
| VoiceDownload | puv |
| VoiceMessages | V, Vap0r1ze, Nickyux |
| VolumeBooster | Nuckyz, sadan |
| WhoReacted | V, Kanna, newwares, paige, BioTomateDE |
| XSOverlay | nyako |
