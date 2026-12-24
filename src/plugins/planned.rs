//! Vencord's plugins that are still to be written, by name, description and
//! original authors. From Vencord (GPL-3.0-or-later); see THIRD_PARTY.md.
//!
//! Left out are its own internals, and what only its web, browser, developer or
//! Vesktop versions have.

/// `(name, description, authors)`, sorted by name.
pub const PLANNED: &[(&str, &str, &[&str])] = &[
    (
        "AccountPanelServerProfile",
        "Right click your account panel in the bottom left to view your profile in the current server",
        &["Nuckyz", "Relitrix"],
    ),
    (
        "AddAttachments",
        "Allows you to add new attachments while editing messages",
        &["Lumap"],
    ),
    (
        "AlwaysAnimate",
        "Animates anything that can be animated",
        &["Fiery"],
    ),
    (
        "AlwaysExpandRoles",
        "Always expands the role list in profile popouts",
        &["Chloe"],
    ),
    (
        "AlwaysTrust",
        "Removes the annoying untrusted domain and suspicious file popup",
        &["zt", "trey"],
    ),
    (
        "AnonymiseFileNames",
        "Anonymise uploaded file names",
        &["fawn"],
    ),
    (
        "AutoDNDWhilePlaying",
        "Automatically updates your online status (online, idle, dnd) when launching games",
        &["thororen"],
    ),
    (
        "BetterFolders",
        "Shows server folders on dedicated sidebar and adds folder related improvements",
        &["Juby210", "AutumnVN", "Nuckyz"],
    ),
    (
        "BetterGifAltText",
        "Change GIF alt text from simply being 'GIF' to containing the gif tags / filename",
        &["V"],
    ),
    (
        "BetterGifPicker",
        "Makes the gif picker open the favourite category by default",
        &["Samwich"],
    ),
    (
        "BetterRoleContext",
        "Adds options to copy role color / edit role / view role icon when right clicking roles in the user profile or in the member list",
        &["V", "goodbee", "NightmareSan"],
    ),
    (
        "BetterRoleDot",
        "Copy role colour on RoleDot (accessibility setting) click. Also allows using both RoleDot and coloured names simultaneously",
        &["V", "AutumnVN"],
    ),
    (
        "BetterSearch",
        "Allows you to use channel message search options that aren't normally available",
        &["theo"],
    ),
    (
        "BetterSessions",
        "Enhances the sessions (devices) menu. Allows you to view exact timestamps, give each session a custom name, and receive notifications about new sessions.",
        &["amia"],
    ),
    (
        "BetterSettings",
        "Enhances your settings-menu-opening experience",
        &["Kyuuhachi"],
    ),
    (
        "BetterUploadButton",
        "Upload with a single click, open menu with right click",
        &["fawn", "V"],
    ),
    (
        "BetterYouTubeEmbeds",
        "Block ads & bypass UMG blocks",
        &["coolelectronics", "lillith <3", "V"],
    ),
    (
        "BiggerStreamPreview",
        "This plugin allows you to enlarge stream previews",
        &["phil"],
    ),
    (
        "BlurNSFW",
        "Blur attachments in NSFW channels until hovered",
        &["V"],
    ),
    ("CallTimer", "Adds a timer to vcs", &["V"]),
    (
        "CharacterCounter",
        "Adds a character counter to the chat input",
        &["thororen", "creations"],
    ),
    (
        "ClearURLs",
        "Automatically removes tracking elements from URLs you send",
        &["adryd", "thororen"],
    ),
    (
        "ClientTheme",
        "Recreation of the old client theme experiment. Add a color to your Discord client theme",
        &["Nuckyz"],
    ),
    (
        "ColorSighted",
        "Removes the colorblind-friendly icons from statuses, just like 2015-2017 Discord",
        &["lewisakura"],
    ),
    (
        "ConsoleJanitor",
        "Disables annoying console messages/errors",
        &["Nuckyz", "sadan"],
    ),
    (
        "ConsoleShortcuts",
        "Adds shorter Aliases for many things on the window. Run `shortcutList` for a list.",
        &["V"],
    ),
    (
        "CopyEmojiMarkdown",
        "Allows you to copy emojis as formatted string (<:blobcatcozy:1026533070955872337>)",
        &["Happy enderman", "Vishnya"],
    ),
    (
        "CopyFileContents",
        "Adds a button to text file attachments to copy their contents",
        &["Obsidian", "Nuckyz"],
    ),
    (
        "CopyUserURLs",
        "Adds a 'Copy User URL' option to the user context menu.",
        &["castdrian"],
    ),
    (
        "CrashHandler",
        "Utility plugin for handling and possibly recovering from crashes without a restart",
        &["Nuckyz"],
    ),
    (
        "CustomCommands",
        "Allows you to create custom slash commands / tags",
        &["V", "Luny"],
    ),
    (
        "CustomIdle",
        "Allows you to set the time before Discord goes idle (or disable auto-idle)",
        &["newwares"],
    ),
    (
        "CustomRPC",
        "Add a fully customisable Rich Presence (Game status) to your Discord profile",
        &["Captain", "AutumnVN", "nin0dev", "c0nnorgg"],
    ),
    (
        "Dearrow",
        "Makes YouTube embed titles and thumbnails less sensationalist, powered by Dearrow",
        &["V"],
    ),
    (
        "Decor",
        "Create and use your own custom avatar decorations, or pick your favorite from the presets.",
        &["Fiery"],
    ),
    (
        "DirectFileDownload",
        "Directly download files from Discord instead of opening them in the browser",
        &["I'm not playing in real life"],
    ),
    (
        "DisableCallIdle",
        "Disables automatically getting kicked from a DM voice call after 3 minutes and being moved to an AFK voice channel.",
        &["Nuckyz"],
    ),
    (
        "DontRoundMyTimestamps",
        "Always rounds relative timestamps down, so 7.6y becomes 7y instead of 8y",
        &["Lexi"],
    ),
    (
        "EditUsers",
        "Customize how users appear in your Discord client.",
        &["V"],
    ),
    (
        "ExpressionManager",
        "Clone Emotes & Stickers. Adds context menu options to quickly clone, edit, or delete them. Also adds Copy & Save options for stickers",
        &["V", "Nuckyz", "Amelia", "sadan"],
    ),
    (
        "F8Break",
        "Pause the client when you press F8 with DevTools (+ breakpoints) open.",
        &["lewisakura"],
    ),
    (
        "FakeNitro",
        "Allows you to send fake emojis/stickers, use nitro themes, and stream in nitro quality",
        &[
            "ArjixWasTaken",
            "D3SOX",
            "V",
            "fawn",
            "Captain",
            "Nuckyz",
            "AutumnVN",
            "sadan",
        ],
    ),
    (
        "FakeProfileThemes",
        "Allows profile theming by hiding the colors in your bio thanks to invisible 3y3 encoding",
        &["Alyxia Sother", "Remty"],
    ),
    (
        "FavoriteEmojiFirst",
        "Puts your favorite emoji first in the emoji autocomplete.",
        &["Syncxv", "V"],
    ),
    (
        "FixCodeblockGap",
        "Removes the gap between codeblocks and text below it",
        &["Grzesiek11"],
    ),
    (
        "FixImagesQuality",
        "Improves quality of images by loading them at their original resolution",
        &["Nuckyz", "V"],
    ),
    (
        "FixSpotifyEmbeds",
        "Fixes spotify embeds being incredibly loud by letting you customise the volume",
        &["V"],
    ),
    (
        "ForceOwnerCrown",
        "Force the owner crown next to usernames even if the server is large.",
        &["D3SOX", "Nickyux"],
    ),
    (
        "FriendInvites",
        "Create and manage friend invite links via slash commands (/create friend invite, /view friend invites, /revoke friend invites).",
        &["afn", "Dziurwa"],
    ),
    (
        "FullSearchContext",
        "Makes the message context menu in message search results have all options you'd expect",
        &["V", "Syncxv"],
    ),
    (
        "GameActivityToggle",
        "Adds a button next to the mic and deafen button to toggle game activity. Right click it to toggle Spotify activity.",
        &["Nuckyz", "RuukuLada"],
    ),
    (
        "GifPaste",
        "Makes picking a gif in the gif picker insert a link into the chatbox instead of instantly sending it",
        &["V"],
    ),
    (
        "GifProviderSwitcher",
        "Allows you to use Tenor or Giphy GIF search instead of Klipy",
        &["Lunascape", "V"],
    ),
    (
        "GreetStickerPicker",
        "Allows you to use any greet sticker instead of only the random one by right-clicking the 'Wave to say hi!' button",
        &["V"],
    ),
    (
        "IgnoreActivities",
        "Ignore activities from showing up on your status ONLY. You can configure which ones are specifically ignored from the Registered Games and Activities tabs, or use the general settings below",
        &["Nuckyz", "Cookie"],
    ),
    (
        "iLoveSpam",
        "Do not hide messages from 'likely spammers'",
        &["botato", "nyako"],
    ),
    (
        "ImageFilename",
        "Display the file name of images & GIFs as a tooltip when hovering over them",
        &["V"],
    ),
    (
        "ImageLink",
        "Never hide image links in messages, even if it's the only content",
        &["Kyuuhachi", "Sqaaakoi"],
    ),
    (
        "ImageZoom",
        "Lets you zoom in to images and gifs. Use scroll wheel to zoom in and shift + scroll wheel to increase lens radius / size",
        &["Syncxv"],
    ),
    (
        "ImplicitRelationships",
        "Shows your implicit relationships in the Friends tab.",
        &["Dolfies"],
    ),
    (
        "IrcColors",
        "Makes username colors in chat unique, like in IRC clients",
        &["Grzesiek11", "jamesbt365"],
    ),
    (
        "JumpToTop",
        "Adds a button to jump to the first message in a channel",
        &["Kaerion"],
    ),
    (
        "KeepCurrentChannel",
        "Attempt to navigate to the channel you were in before switching accounts or loading Discord.",
        &["Nuckyz"],
    ),
    (
        "LoadingQuotes",
        "Replace Discords loading quotes",
        &["V", "KraXen72", "UlyssesZhan"],
    ),
    (
        "MemberCount",
        "Shows the number of online members, total members, and users in voice channels on the server — in the member list and tooltip.",
        &["V", "Commandtechno", "Apexo"],
    ),
    (
        "MentionAvatars",
        "Shows user avatars and role icons inside mentions",
        &["V", "SerStars"],
    ),
    (
        "MessageClickActions",
        "Hold Backspace and click to delete, double click to edit/reply",
        &["V"],
    ),
    (
        "MessageLatency",
        "Displays an indicator for messages that took ≥n seconds to send",
        &["arHSM"],
    ),
    (
        "MessageLinkEmbeds",
        "Adds a preview to messages that link another message",
        &["sunnie", "V", "RyanCaoDev"],
    ),
    (
        "MessageLogger",
        "Temporarily logs deleted and edited messages.",
        &[
            "rushii",
            "V",
            "AutumnVN",
            "Nickyux",
            "Kyuuhachi",
            "sadan",
            "f3tch",
        ],
    ),
    (
        "MoreQuickReactions",
        "Increases the number of reactions available in the Quick React hover menu",
        &["i am me"],
    ),
    (
        "MusicRichPresence",
        "Rich Presence for Last.FM/Listenbrainz",
        &[
            "rini",
            "V",
            "angelcube",
            "RuiNtD",
            "blahaj.zip",
            "archer_uwu",
        ],
    ),
    (
        "MutedServersActivityBadge",
        "Keeps the servers activity badge visible even when server is muted.",
        &["NiNoX"],
    ),
    (
        "MutualGroupDMs",
        "Shows mutual group dms in profiles",
        &["amia"],
    ),
    (
        "NewGuildSettings",
        "Automatically mute new servers and change various other settings upon joining",
        &["Glitchy", "Nuckyz", "carince", "Mopi", "GabiRP"],
    ),
    (
        "NoBlockedMessages",
        "Hides all blocked/ignored messages from chat completely",
        &["rushii", "Samu", "jamesbt365"],
    ),
    (
        "NoDevtoolsWarning",
        "Disables the 'HOLD UP' banner in the console. As a side effect, also prevents Discord from hiding your token, which prevents random logouts.",
        &["V"],
    ),
    ("NoF1", "Disables F1 help bind.", &["Cynosphere"]),
    (
        "NoMaskedUrlPaste",
        "Pasting a link while having text selected will not paste as masked URL",
        &["CatNoir"],
    ),
    (
        "NoMiddleClickPaste",
        "Disable Linux middle-click paste - Linux only",
        &["Darxoon"],
    ),
    ("NoMosaic", "Removes Discord image mosaic", &["AutumnVN"]),
    (
        "NoOnboardingDelay",
        "Skips the slow and annoying onboarding delay",
        &["nekohaxx"],
    ),
    (
        "NoPendingCount",
        "Removes the ping count of incoming friend requests, message requests, and nitro offers.",
        &["amia"],
    ),
    (
        "NoProfileThemes",
        "Completely removes Nitro profile themes from everyone but yourself",
        &["TheKodeToad"],
    ),
    (
        "NoReplyMention",
        "Disables reply pings by default",
        &["DustyAngel47", "rae", "pylix", "outfoxxed"],
    ),
    (
        "NoServerEmojis",
        "Do not show server emojis in the autocomplete menu.",
        &["UlyssesZhan"],
    ),
    (
        "NoSystemBadge",
        "Disables the taskbar and system tray unread count badge.",
        &["rushii"],
    ),
    (
        "NotificationVolume",
        "Save your ears and set a separate volume for notifications and in-app sounds",
        &["philipbry"],
    ),
    (
        "NoTrack",
        "Disable Discord's tracking (analytics/'science'), metrics and Sentry crash reporting",
        &["Cynosphere", "V", "Nuckyz", "arrow", "Cramber"],
    ),
    (
        "NoTypingAnimation",
        "Disables the CPU-intensive typing dots animation",
        &["AutumnVN"],
    ),
    (
        "NoUnblockToJump",
        "Allows you to jump to messages of blocked or ignored users and likely spammers without unblocking them",
        &["rini"],
    ),
    ("oneko", "cat follow mouse (real)", &["V", "adryd"]),
    (
        "OnePingPerDM",
        "If unread messages are sent by a user in DMs multiple times, you'll only receive one audio ping. Read the messages to reset the limit",
        &["ProffDea"],
    ),
    (
        "OpenInApp",
        "Open links in their respective apps instead of your browser",
        &["V", "Chloe"],
    ),
    (
        "OverrideForumDefaults",
        "Allows you to override default forum layout/sort order. you can still change it on a per-channel basis",
        &["Inbestigator"],
    ),
    (
        "PauseInvitesForever",
        "Brings back the option to pause invites indefinitely that stupit Discord removed.",
        &["Dolfies", "amia"],
    ),
    (
        "PermissionFreeWill",
        "Disables the client-side restrictions for channel permission management.",
        &["lewisakura"],
    ),
    (
        "PermissionsViewer",
        "View the permissions a user or channel has, and the roles of a server",
        &["Nuckyz", "V"],
    ),
    (
        "petpet",
        "Adds a /petpet slash command to create headpet gifs from any image",
        &["V", "u32"],
    ),
    (
        "PictureInPicture",
        "Adds picture in picture to videos (next to the Download button)",
        &["Lumap"],
    ),
    (
        "PinDMs",
        "Allows you to pin private channels to the top of your DM list. To pin/unpin or re-order pins, right click DMs",
        &["V", "Syncxv"],
    ),
    (
        "PlainFolderIcon",
        "Dont show the small guild icons in folders",
        &["botato"],
    ),
    (
        "PlatformIndicators",
        "Adds platform indicators (Desktop, Mobile, Web...) to users",
        &["kemo", "sunnie", "Nuckyz", "V"],
    ),
    (
        "PreviewMessage",
        "Lets you preview your message before sending it.",
        &["Syncxv"],
    ),
    (
        "QuickMention",
        "Adds a quick mention button to the message actions bar",
        &["kemo"],
    ),
    (
        "QuickReply",
        "Reply to (ctrl + up/down) and edit (ctrl + shift + up/down) messages via keybinds",
        &["fawn", "V", "pylix"],
    ),
    (
        "ReactErrorDecoder",
        "Replaces \"Minified React Error\" with the actual error.",
        &["Cynosphere", "maisy"],
    ),
    (
        "ReadAllNotificationsButton",
        "Read all server notifications with a single button click!",
        &["kemo"],
    ),
    (
        "RelationshipNotifier",
        "Notifies you when a friend, group chat, or server removes you.",
        &["nick"],
    ),
    (
        "ReplaceGoogleSearch",
        "Replaces the Google search with different Engine(s)",
        &["Moxxie", "Ethan"],
    ),
    (
        "ReplyTimestamp",
        "Shows a timestamp on replied-message previews",
        &["Kyuuhachi"],
    ),
    (
        "RevealAllSpoilers",
        "Reveal all spoilers in a message by Ctrl-clicking a spoiler, or in the chat with Ctrl+Shift-click",
        &["whqwert"],
    ),
    (
        "ReverseImageSearch",
        "Adds ImageSearch to image context menus",
        &["V", "Nuckyz"],
    ),
    (
        "ReviewDB",
        "Review other users (Adds a new settings to profiles)",
        &["mantikafasi", "V"],
    ),
    (
        "RoleColorEverywhere",
        "Adds the top role color anywhere possible",
        &[
            "King Fish",
            "lewisakura",
            "AutumnVN",
            "Kyuuhachi",
            "jamesbt365",
        ],
    ),
    (
        "SecretRingToneEnabler",
        "Always play the secret version of the discord ringtone (except during special ringtone events)",
        &["Andrew-DLO", "Fiery", "RamziAH"],
    ),
    (
        "SendTimestamps",
        "Send timestamps easily via chat box button & text shortcuts. Read the extended description!",
        &["V", "\\\\\\\\GGTyler\\\\\\\\", "Grzesiek11"],
    ),
    (
        "ServerInfo",
        "Allows you to view info about a server",
        &["V", "Nuckyz"],
    ),
    (
        "ServerListIndicators",
        "Add online friend count or server count in the server list",
        &["rini"],
    ),
    (
        "ShikiCodeblocks",
        "Brings vscode-style codeblocks into Discord, powered by Shiki",
        &["Vap0r1ze"],
    ),
    (
        "ShowAllMessageButtons",
        "Always show all message buttons no matter if you are holding the shift key or not.",
        &["Nuckyz"],
    ),
    (
        "ShowConnections",
        "Show connected accounts in user popouts and the DM sidebar",
        &["TheKodeToad"],
    ),
    (
        "ShowHiddenChannels",
        "Shows hidden channels. Discord heavily limited this functionality. More info in the plugin settings.",
        &[
            "BigDuck",
            "Average React Enjoyer",
            "D3SOX",
            "V",
            "Nuckyz",
            "Nickyux",
            "rini",
        ],
    ),
    (
        "ShowHiddenThings",
        "Displays various hidden & moderator-only things regardless of permissions.",
        &["Dolfies"],
    ),
    (
        "ShowMeYourName",
        "Display usernames next to nicks, or no nicks at all",
        &["rini", "TheKodeToad", "rae"],
    ),
    (
        "ShowTimeoutDuration",
        "Shows how much longer a user's timeout will last, either in the timeout icon tooltip or next to it",
        &["V", "Sqaaakoi"],
    ),
    (
        "SilentMessageToggle",
        "Adds a button to the chat bar to toggle sending a silent message.",
        &["Nuckyz", "CatNoir"],
    ),
    (
        "SilentTyping",
        "Hide that you are typing",
        &["V", "rini", "Im_Banana"],
    ),
    (
        "SortFriendRequests",
        "Sorts friend requests by date of receipt",
        &["Megumin"],
    ),
    (
        "SpotifyControls",
        "Adds a Spotify player above the account panel",
        &["V", "afn", "KraXen72", "Av32000", "nin0dev"],
    ),
    (
        "SpotifyCrack",
        "Free listen along, no auto-pausing in voice chat, and allows activity to continue playing when idling",
        &["Cynosphere", "Nuckyz"],
    ),
    (
        "SpotifyShareCommands",
        "Share your current Spotify track, album or artist via slash command (/track, /album, /artist)",
        &["katlyn"],
    ),
    (
        "StartupTimings",
        "Adds Startup Timings to the Settings menu",
        &["Megumin"],
    ),
    (
        "StickerPaste",
        "Makes picking a sticker in the sticker picker insert it into the chatbox instead of instantly sending",
        &["Im_Banana"],
    ),
    (
        "StreamerModeOnStream",
        "Automatically enables streamer mode when you start streaming in Discord",
        &["icedmarina"],
    ),
    (
        "SuperReactionTweaks",
        "Customize the limit of Super Reactions playing at once, and super react by default",
        &["Fiery", "ant0n"],
    ),
    (
        "TextReplace",
        "Replace text in your messages. You can find pre-made rules in the #textreplace-rules channel in Vencord's Server",
        &["AutumnVN", "TheKodeToad"],
    ),
    (
        "ThemeAttributes",
        "Adds data attributes to various elements for theming purposes",
        &["V", "BoardTM"],
    ),
    (
        "Translate",
        "Translate messages with Google Translate, DeepL or Kagi.",
        &["V", "AshtonMemer", "koish1"],
    ),
    (
        "TypingIndicator",
        "Adds an indicator if someone is typing on a channel.",
        &["Nuckyz", "fawn", "Sqaaakoi"],
    ),
    (
        "TypingTweaks",
        "Show avatars and role colours in the typing indicator",
        &["zt", "sadan"],
    ),
    (
        "Unindent",
        "Trims leading indentation from codeblocks",
        &["V"],
    ),
    (
        "UnlockedAvatarZoom",
        "Allows you to zoom in further in the image crop tool when changing your avatar",
        &["nakoyasha"],
    ),
    (
        "UnsuppressEmbeds",
        "Allows you to unsuppress embeds in messages",
        &["rad", "HypedDomi"],
    ),
    (
        "UserMessagesPronouns",
        "Adds pronouns to chat user messages",
        &["Tyman", "TheKodeToad", "V", "Elvyra"],
    ),
    (
        "UserVoiceShow",
        "Shows an indicator when a user is in a Voice Channel",
        &["Nuckyz", "LordElias"],
    ),
    (
        "USRBG",
        "Displays user banners from USRBG, allowing anyone to get a banner without Nitro",
        &["AutumnVN", "katlyn", "pylix", "TheKodeToad"],
    ),
    (
        "ValidReply",
        "Fixes \"Message could not be loaded\" upon hovering over the reply",
        &["newwares"],
    ),
    (
        "ValidUser",
        "Fix mentions for unknown users showing up as '@unknown-user' (hover over a mention to fix it)",
        &["V", "Dolfies"],
    ),
    (
        "VcNarrator",
        "Announces when users join, leave, or move voice channels via narrator",
        &["V"],
    ),
    (
        "VencordToolbox",
        "Adds a button to the titlebar that houses Vencord quick actions",
        &["V", "AutumnVN"],
    ),
    (
        "ViewIcons",
        "Makes avatars and banners in user profiles clickable, adds View Icon/Banner/Avatar Decoration entries in the user, server and group channel context menu.",
        &["V", "TheKodeToad", "Nuckyz", "verticalsync."],
    ),
    (
        "ViewRaw",
        "Copy and view the raw content/data of any message, channel or guild",
        &["King Fish", "V", "rad", "lillith <3"],
    ),
    (
        "VoiceChatDoubleClick",
        "Join voice chats via double click instead of single click",
        &["V", "D3SOX"],
    ),
    (
        "VoiceDownload",
        "Adds a download to voice messages. (Opens a new browser tab)",
        &["puv"],
    ),
    (
        "VoiceMessages",
        "Allows you to send voice messages like on mobile. To do so, right click the upload button and click Send Voice Message",
        &["V", "Vap0r1ze", "Nickyux"],
    ),
    (
        "VolumeBooster",
        "Allows you to set the user and stream volume above the default maximum",
        &["Nuckyz", "sadan"],
    ),
    (
        "WhoReacted",
        "Renders the avatars of users who reacted to a message",
        &["V", "Kanna", "newwares", "paige", "BioTomateDE"],
    ),
    (
        "XSOverlay",
        "Forwards discord notifications to XSOverlay, for easy viewing in VR",
        &["nyako"],
    ),
];
