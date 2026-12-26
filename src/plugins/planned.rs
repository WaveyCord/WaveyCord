//! The plugins that are still to be written, by name and description.
//!
//! Left out are its own internals, and what only its web, browser, developer or
//! Vesktop versions have.

/// `(name, description, lines)`, sorted by name. The lines are how many Vencord's own has,
/// where that is known.
pub const PLANNED: &[(&str, &str, Option<usize>)] = &[
    (
        "AccountPanelServerProfile",
        "Right click your account panel in the bottom left to view your profile in the current server",
        Some(130),
    ),
    (
        "AddAttachments",
        "Allows you to add new attachments while editing messages",
        Some(159),
    ),
    (
        "AlwaysExpandRoles",
        "Always expands the role list in profile popouts",
        Some(46),
    ),
    (
        "AutoDNDWhilePlaying",
        "Automatically updates your online status (online, idle, dnd) when launching games",
        Some(62),
    ),
    (
        "BetterFolders",
        "Shows server folders on dedicated sidebar and adds folder related improvements",
        Some(504),
    ),
    (
        "BetterGifAltText",
        "Change GIF alt text from simply being 'GIF' to containing the gif tags / filename",
        Some(72),
    ),
    (
        "BetterGifPicker",
        "Makes the gif picker open the favourite category by default",
        Some(26),
    ),
    (
        "BetterRoleContext",
        "Adds options to copy role color / edit role / view role icon when right clicking roles in the user profile or in the member list",
        Some(215),
    ),
    (
        "BetterRoleDot",
        "Copy role colour on RoleDot (accessibility setting) click. Also allows using both RoleDot and coloured names simultaneously",
        Some(92),
    ),
    (
        "BetterSearch",
        "Allows you to use channel message search options that aren't normally available",
        None,
    ),
    (
        "BetterSessions",
        "Enhances the sessions (devices) menu. Allows you to view exact timestamps, give each session a custom name, and receive notifications about new sessions.",
        Some(595),
    ),
    (
        "BetterSettings",
        "Enhances your settings-menu-opening experience",
        Some(220),
    ),
    (
        "BetterUploadButton",
        "Upload with a single click, open menu with right click",
        Some(47),
    ),
    ("BetterYouTubeEmbeds", "Block ads & bypass UMG blocks", None),
    (
        "BiggerStreamPreview",
        "This plugin allows you to enlarge stream previews",
        Some(98),
    ),
    (
        "BlurNSFW",
        "Blur attachments in NSFW channels until hovered",
        Some(78),
    ),
    ("CallTimer", "Adds a timer to vcs", Some(104)),
    (
        "CharacterCounter",
        "Adds a character counter to the chat input",
        Some(90),
    ),
    (
        "ClientTheme",
        "Recreation of the old client theme experiment. Add a color to your Discord client theme",
        Some(324),
    ),
    (
        "ColorSighted",
        "Removes the colorblind-friendly icons from statuses, just like 2015-2017 Discord",
        Some(44),
    ),
    (
        "CopyEmojiMarkdown",
        "Allows you to copy emojis as formatted string (<:blobcatcozy:1026533070955872337>)",
        Some(76),
    ),
    (
        "CopyFileContents",
        "Adds a button to text file attachments to copy their contents",
        Some(80),
    ),
    (
        "CrashHandler",
        "Utility plugin for handling and possibly recovering from crashes without a restart",
        Some(211),
    ),
    (
        "CustomCommands",
        "Allows you to create custom slash commands / tags",
        Some(393),
    ),
    (
        "CustomIdle",
        "Allows you to set the time before Discord goes idle (or disable auto-idle)",
        Some(83),
    ),
    (
        "CustomRPC",
        "Add a fully customisable Rich Presence (Game status) to your Discord profile",
        Some(616),
    ),
    (
        "Dearrow",
        "Makes YouTube embed titles and thumbnails less sensationalist, powered by Dearrow",
        Some(216),
    ),
    (
        "Decor",
        "Create and use your own custom avatar decorations, or pick your favorite from the presets.",
        Some(1479),
    ),
    (
        "DirectFileDownload",
        "Directly download files from Discord instead of opening them in the browser",
        Some(79),
    ),
    (
        "DisableCallIdle",
        "Disables automatically getting kicked from a DM voice call after 3 minutes and being moved to an AFK voice channel.",
        Some(45),
    ),
    (
        "DontRoundMyTimestamps",
        "Always rounds relative timestamps down, so 7.6y becomes 7y instead of 8y",
        Some(36),
    ),
    (
        "EditUsers",
        "Customize how users appear in your Discord client.",
        None,
    ),
    (
        "ExpressionManager",
        "Clone Emotes & Stickers. Adds context menu options to quickly clone, edit, or delete them. Also adds Copy & Save options for stickers",
        Some(768),
    ),
    (
        "F8Break",
        "Pause the client when you press F8 with DevTools (+ breakpoints) open.",
        Some(43),
    ),
    (
        "FakeNitro",
        "Allows you to send fake emojis/stickers, use nitro themes, and stream in nitro quality",
        Some(952),
    ),
    (
        "FakeProfileThemes",
        "Allows profile theming by hiding the colors in your bio thanks to invisible 3y3 encoding",
        Some(250),
    ),
    (
        "FavoriteEmojiFirst",
        "Puts your favorite emoji first in the emoji autocomplete.",
        Some(89),
    ),
    (
        "FixCodeblockGap",
        "Removes the gap between codeblocks and text below it",
        Some(36),
    ),
    (
        "FixImagesQuality",
        "Improves quality of images by loading them at their original resolution",
        Some(107),
    ),
    (
        "FixSpotifyEmbeds",
        "Fixes spotify embeds being incredibly loud by letting you customise the volume",
        Some(91),
    ),
    (
        "ForceOwnerCrown",
        "Force the owner crown next to usernames even if the server is large.",
        Some(49),
    ),
    (
        "FriendInvites",
        "Create and manage friend invite links via slash commands (/create friend invite, /view friend invites, /revoke friend invites).",
        Some(81),
    ),
    (
        "FullSearchContext",
        "Makes the message context menu in message search results have all options you'd expect",
        Some(113),
    ),
    (
        "GameActivityToggle",
        "Adds a button next to the mic and deafen button to toggle game activity. Right click it to toggle Spotify activity.",
        Some(144),
    ),
    (
        "GifPaste",
        "Makes picking a gif in the gif picker insert a link into the chatbox instead of instantly sending it",
        Some(44),
    ),
    (
        "GreetStickerPicker",
        "Allows you to use any greet sticker instead of only the random one by right-clicking the 'Wave to say hi!' button",
        Some(191),
    ),
    (
        "IgnoreActivities",
        "Ignore activities from showing up on your status ONLY. You can configure which ones are specifically ignored from the Registered Games and Activities tabs, or use the general settings below",
        Some(319),
    ),
    (
        "iLoveSpam",
        "Do not hide messages from 'likely spammers'",
        Some(36),
    ),
    (
        "ImageLink",
        "Never hide image links in messages, even if it's the only content",
        Some(26),
    ),
    (
        "ImplicitRelationships",
        "Shows your implicit relationships in the Friends tab.",
        Some(176),
    ),
    (
        "IrcColors",
        "Makes username colors in chat unique, like in IRC clients",
        Some(142),
    ),
    (
        "JumpToTop",
        "Adds a button to jump to the first message in a channel",
        Some(54),
    ),
    (
        "KeepCurrentChannel",
        "Attempt to navigate to the channel you were in before switching accounts or loading Discord.",
        Some(101),
    ),
    (
        "LoadingQuotes",
        "Replace Discords loading quotes",
        Some(101),
    ),
    (
        "MemberCount",
        "Shows the number of online members, total members, and users in voice channels on the server — in the member list and tooltip.",
        Some(343),
    ),
    (
        "MentionAvatars",
        "Shows user avatars and role icons inside mentions",
        Some(126),
    ),
    (
        "MessageClickActions",
        "Hold Backspace and click to delete, double click to edit/reply",
        Some(126),
    ),
    (
        "MessageLatency",
        "Displays an indicator for messages that took ≥n seconds to send",
        Some(207),
    ),
    (
        "MessageLinkEmbeds",
        "Adds a preview to messages that link another message",
        Some(409),
    ),
    (
        "MoreQuickReactions",
        "Increases the number of reactions available in the Quick React hover menu",
        Some(39),
    ),
    (
        "MusicRichPresence",
        "Rich Presence for Last.FM/Listenbrainz",
        Some(682),
    ),
    (
        "MutedServersActivityBadge",
        "Keeps the servers activity badge visible even when server is muted.",
        Some(25),
    ),
    (
        "MutualGroupDMs",
        "Shows mutual group dms in profiles",
        Some(228),
    ),
    (
        "NewGuildSettings",
        "Automatically mute new servers and change various other settings upon joining",
        Some(152),
    ),
    (
        "NoBlockedMessages",
        "Hides all blocked/ignored messages from chat completely",
        Some(111),
    ),
    (
        "NoDevtoolsWarning",
        "Disables the 'HOLD UP' banner in the console. As a side effect, also prevents Discord from hiding your token, which prevents random logouts.",
        Some(34),
    ),
    ("NoF1", "Disables F1 help bind.", Some(36)),
    (
        "NoMaskedUrlPaste",
        "Pasting a link while having text selected will not paste as masked URL",
        Some(24),
    ),
    (
        "NoMiddleClickPaste",
        "Disable Linux middle-click paste - Linux only",
        Some(29),
    ),
    ("NoMosaic", "Removes Discord image mosaic", Some(53)),
    (
        "NoOnboardingDelay",
        "Skips the slow and annoying onboarding delay",
        Some(36),
    ),
    (
        "NoPendingCount",
        "Removes the ping count of incoming friend requests, message requests, and nitro offers.",
        Some(100),
    ),
    (
        "NoProfileThemes",
        "Completely removes Nitro profile themes from everyone but yourself",
        Some(39),
    ),
    (
        "NoReplyMention",
        "Disables reply pings by default",
        Some(91),
    ),
    (
        "NoServerEmojis",
        "Do not show server emojis in the autocomplete menu.",
        Some(57),
    ),
    (
        "NoSystemBadge",
        "Disables the taskbar and system tray unread count badge.",
        Some(42),
    ),
    (
        "NotificationVolume",
        "Save your ears and set a separate volume for notifications and in-app sounds",
        Some(36),
    ),
    (
        "NoTrack",
        "Disable Discord's tracking (analytics/'science'), metrics and Sentry crash reporting",
        Some(144),
    ),
    (
        "NoTypingAnimation",
        "Disables the CPU-intensive typing dots animation",
        Some(24),
    ),
    (
        "NoUnblockToJump",
        "Allows you to jump to messages of blocked or ignored users and likely spammers without unblocking them",
        Some(36),
    ),
    ("oneko", "cat follow mouse (real)", Some(40)),
    (
        "OnePingPerDM",
        "If unread messages are sent by a user in DMs multiple times, you'll only receive one audio ping. Read the messages to reset the limit",
        Some(70),
    ),
    (
        "OpenInApp",
        "Open links in their respective apps instead of your browser",
        Some(193),
    ),
    (
        "OverrideForumDefaults",
        "Allows you to override default forum layout/sort order. you can still change it on a per-channel basis",
        Some(55),
    ),
    (
        "PauseInvitesForever",
        "Brings back the option to pause invites indefinitely that stupit Discord removed.",
        Some(79),
    ),
    (
        "PermissionFreeWill",
        "Disables the client-side restrictions for channel permission management.",
        Some(59),
    ),
    (
        "PermissionsViewer",
        "View the permissions a user or channel has, and the roles of a server",
        Some(998),
    ),
    (
        "petpet",
        "Adds a /petpet slash command to create headpet gifs from any image",
        Some(227),
    ),
    (
        "PictureInPicture",
        "Adds picture in picture to videos (next to the Download button)",
        Some(94),
    ),
    (
        "PinDMs",
        "Allows you to pin private channels to the top of your DM list. To pin/unpin or re-order pins, right click DMs",
        Some(808),
    ),
    (
        "PlainFolderIcon",
        "Dont show the small guild icons in folders",
        Some(53),
    ),
    (
        "PreviewMessage",
        "Lets you preview your message before sending it.",
        Some(136),
    ),
    (
        "QuickMention",
        "Adds a quick mention button to the message actions bar",
        Some(61),
    ),
    (
        "QuickReply",
        "Reply to (ctrl + up/down) and edit (ctrl + shift + up/down) messages via keybinds",
        Some(236),
    ),
    (
        "ReactErrorDecoder",
        "Replaces \"Minified React Error\" with the actual error.",
        Some(60),
    ),
    (
        "RelationshipNotifier",
        "Notifies you when a friend, group chat, or server removes you.",
        Some(473),
    ),
    (
        "ReplaceGoogleSearch",
        "Replaces the Google search with different Engine(s)",
        Some(141),
    ),
    (
        "ReplyTimestamp",
        "Shows a timestamp on replied-message previews",
        Some(79),
    ),
    (
        "RevealAllSpoilers",
        "Reveal all spoilers in a message by Ctrl-clicking a spoiler, or in the chat with Ctrl+Shift-click",
        Some(58),
    ),
    (
        "ReverseImageSearch",
        "Adds ImageSearch to image context menus",
        Some(122),
    ),
    (
        "ReviewDB",
        "Review other users (Adds a new settings to profiles)",
        Some(1605),
    ),
    (
        "RoleColorEverywhere",
        "Adds the top role color anywhere possible",
        Some(229),
    ),
    (
        "SecretRingToneEnabler",
        "Always play the secret version of the discord ringtone (except during special ringtone events)",
        Some(42),
    ),
    (
        "SendTimestamps",
        "Send timestamps easily via chat box button & text shortcuts. Read the extended description!",
        Some(242),
    ),
    (
        "ServerInfo",
        "Allows you to view info about a server",
        Some(409),
    ),
    (
        "ServerListIndicators",
        "Add online friend count or server count in the server list",
        Some(128),
    ),
    (
        "ShikiCodeblocks",
        "Brings vscode-style codeblocks into Discord, powered by Shiki",
        Some(1270),
    ),
    (
        "ShowAllMessageButtons",
        "Always show all message buttons no matter if you are holding the shift key or not.",
        Some(38),
    ),
    (
        "ShowConnections",
        "Show connected accounts in user popouts and the DM sidebar",
        Some(232),
    ),
    (
        "ShowHiddenChannels",
        "Shows hidden channels. Discord heavily limited this functionality. More info in the plugin settings.",
        Some(1002),
    ),
    (
        "ShowHiddenThings",
        "Displays various hidden & moderator-only things regardless of permissions.",
        Some(99),
    ),
    (
        "ShowMeYourName",
        "Display usernames next to nicks, or no nicks at all",
        Some(128),
    ),
    (
        "ShowTimeoutDuration",
        "Shows how much longer a user's timeout will last, either in the timeout icon tooltip or next to it",
        Some(109),
    ),
    (
        "SilentMessageToggle",
        "Adds a button to the chat bar to toggle sending a silent message.",
        Some(114),
    ),
    ("SilentTyping", "Hide that you are typing", Some(161)),
    (
        "SortFriendRequests",
        "Sorts friend requests by date of receipt",
        Some(110),
    ),
    (
        "SpotifyControls",
        "Adds a Spotify player above the account panel",
        Some(973),
    ),
    (
        "SpotifyCrack",
        "Free listen along, no auto-pausing in voice chat, and allows activity to continue playing when idling",
        Some(70),
    ),
    (
        "SpotifyShareCommands",
        "Share your current Spotify track, album or artist via slash command (/track, /album, /artist)",
        Some(108),
    ),
    (
        "StartupTimings",
        "Adds Startup Timings to the Settings menu",
        Some(196),
    ),
    (
        "StickerPaste",
        "Makes picking a sticker in the sticker picker insert it into the chatbox instead of instantly sending",
        Some(25),
    ),
    (
        "StreamerModeOnStream",
        "Automatically enables streamer mode when you start streaming in Discord",
        Some(46),
    ),
    (
        "SuperReactionTweaks",
        "Customize the limit of Super Reactions playing at once, and super react by default",
        Some(72),
    ),
    (
        "TextReplace",
        "Replace text in your messages. You can find pre-made rules in the #textreplace-rules channel in Vencord's Server",
        Some(298),
    ),
    (
        "ThemeAttributes",
        "Adds data attributes to various elements for theming purposes",
        Some(86),
    ),
    (
        "TypingIndicator",
        "Adds an indicator if someone is typing on a channel.",
        Some(212),
    ),
    (
        "TypingTweaks",
        "Show avatars and role colours in the typing indicator",
        Some(187),
    ),
    (
        "Unindent",
        "Trims leading indentation from codeblocks",
        Some(66),
    ),
    (
        "UnlockedAvatarZoom",
        "Allows you to zoom in further in the image crop tool when changing your avatar",
        Some(35),
    ),
    (
        "UnsuppressEmbeds",
        "Allows you to unsuppress embeds in messages",
        Some(70),
    ),
    (
        "UserMessagesPronouns",
        "Adds pronouns to chat user messages",
        Some(213),
    ),
    (
        "UserVoiceShow",
        "Shows an indicator when a user is in a Voice Channel",
        Some(358),
    ),
    (
        "USRBG",
        "Displays user banners from USRBG, allowing anyone to get a banner without Nitro",
        Some(131),
    ),
    (
        "ValidReply",
        "Fixes \"Message could not be loaded\" upon hovering over the reply",
        Some(109),
    ),
    (
        "ValidUser",
        "Fix mentions for unknown users showing up as '@unknown-user' (hover over a mention to fix it)",
        Some(215),
    ),
    (
        "VcNarrator",
        "Announces when users join, leave, or move voice channels via narrator",
        Some(502),
    ),
    (
        "VencordToolbox",
        "Adds a button to the titlebar that houses Vencord quick actions",
        Some(441),
    ),
    (
        "ViewIcons",
        "Makes avatars and banners in user profiles clickable, adds View Icon/Banner/Avatar Decoration entries in the user, server and group channel context menu.",
        Some(241),
    ),
    (
        "ViewRaw",
        "Copy and view the raw content/data of any message, channel or guild",
        Some(230),
    ),
    (
        "VoiceChatDoubleClick",
        "Join voice chats via double click instead of single click",
        Some(90),
    ),
    (
        "VoiceDownload",
        "Adds a download to voice messages. (Opens a new browser tab)",
        Some(67),
    ),
    (
        "VoiceMessages",
        "Allows you to send voice messages like on mobile. To do so, right click the upload button and click Send Voice Message",
        Some(586),
    ),
    (
        "VolumeBooster",
        "Allows you to set the user and stream volume above the default maximum",
        Some(151),
    ),
    (
        "WhoReacted",
        "Renders the avatars of users who reacted to a message",
        Some(173),
    ),
    (
        "XSOverlay",
        "Forwards discord notifications to XSOverlay, for easy viewing in VR",
        Some(416),
    ),
];
