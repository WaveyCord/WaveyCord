//! Vencord's plugins that are still to be written, by name and
//! description. From Vencord (GPL-3.0-or-later); see THIRD_PARTY.md for its authors.
//!
//! Left out are its own internals, and what only its web, browser, developer or
//! Vesktop versions have.

/// `(name, description)`, sorted by name.
pub const PLANNED: &[(&str, &str)] = &[
    (
        "AccountPanelServerProfile",
        "Right click your account panel in the bottom left to view your profile in the current server",
    ),
    (
        "AddAttachments",
        "Allows you to add new attachments while editing messages",
    ),
    (
        "AlwaysExpandRoles",
        "Always expands the role list in profile popouts",
    ),
    (
        "AutoDNDWhilePlaying",
        "Automatically updates your online status (online, idle, dnd) when launching games",
    ),
    (
        "BetterFolders",
        "Shows server folders on dedicated sidebar and adds folder related improvements",
    ),
    (
        "BetterGifAltText",
        "Change GIF alt text from simply being 'GIF' to containing the gif tags / filename",
    ),
    (
        "BetterGifPicker",
        "Makes the gif picker open the favourite category by default",
    ),
    (
        "BetterRoleContext",
        "Adds options to copy role color / edit role / view role icon when right clicking roles in the user profile or in the member list",
    ),
    (
        "BetterRoleDot",
        "Copy role colour on RoleDot (accessibility setting) click. Also allows using both RoleDot and coloured names simultaneously",
    ),
    (
        "BetterSearch",
        "Allows you to use channel message search options that aren't normally available",
    ),
    (
        "BetterSessions",
        "Enhances the sessions (devices) menu. Allows you to view exact timestamps, give each session a custom name, and receive notifications about new sessions.",
    ),
    (
        "BetterSettings",
        "Enhances your settings-menu-opening experience",
    ),
    (
        "BetterUploadButton",
        "Upload with a single click, open menu with right click",
    ),
    ("BetterYouTubeEmbeds", "Block ads & bypass UMG blocks"),
    (
        "BiggerStreamPreview",
        "This plugin allows you to enlarge stream previews",
    ),
    (
        "BlurNSFW",
        "Blur attachments in NSFW channels until hovered",
    ),
    ("CallTimer", "Adds a timer to vcs"),
    (
        "CharacterCounter",
        "Adds a character counter to the chat input",
    ),
    (
        "ClientTheme",
        "Recreation of the old client theme experiment. Add a color to your Discord client theme",
    ),
    (
        "ColorSighted",
        "Removes the colorblind-friendly icons from statuses, just like 2015-2017 Discord",
    ),
    (
        "CopyEmojiMarkdown",
        "Allows you to copy emojis as formatted string (<:blobcatcozy:1026533070955872337>)",
    ),
    (
        "CopyFileContents",
        "Adds a button to text file attachments to copy their contents",
    ),
    (
        "CrashHandler",
        "Utility plugin for handling and possibly recovering from crashes without a restart",
    ),
    (
        "CustomCommands",
        "Allows you to create custom slash commands / tags",
    ),
    (
        "CustomIdle",
        "Allows you to set the time before Discord goes idle (or disable auto-idle)",
    ),
    (
        "CustomRPC",
        "Add a fully customisable Rich Presence (Game status) to your Discord profile",
    ),
    (
        "Dearrow",
        "Makes YouTube embed titles and thumbnails less sensationalist, powered by Dearrow",
    ),
    (
        "Decor",
        "Create and use your own custom avatar decorations, or pick your favorite from the presets.",
    ),
    (
        "DirectFileDownload",
        "Directly download files from Discord instead of opening them in the browser",
    ),
    (
        "DisableCallIdle",
        "Disables automatically getting kicked from a DM voice call after 3 minutes and being moved to an AFK voice channel.",
    ),
    (
        "DontRoundMyTimestamps",
        "Always rounds relative timestamps down, so 7.6y becomes 7y instead of 8y",
    ),
    (
        "EditUsers",
        "Customize how users appear in your Discord client.",
    ),
    (
        "ExpressionManager",
        "Clone Emotes & Stickers. Adds context menu options to quickly clone, edit, or delete them. Also adds Copy & Save options for stickers",
    ),
    (
        "F8Break",
        "Pause the client when you press F8 with DevTools (+ breakpoints) open.",
    ),
    (
        "FakeNitro",
        "Allows you to send fake emojis/stickers, use nitro themes, and stream in nitro quality",
    ),
    (
        "FakeProfileThemes",
        "Allows profile theming by hiding the colors in your bio thanks to invisible 3y3 encoding",
    ),
    (
        "FavoriteEmojiFirst",
        "Puts your favorite emoji first in the emoji autocomplete.",
    ),
    (
        "FixCodeblockGap",
        "Removes the gap between codeblocks and text below it",
    ),
    (
        "FixImagesQuality",
        "Improves quality of images by loading them at their original resolution",
    ),
    (
        "FixSpotifyEmbeds",
        "Fixes spotify embeds being incredibly loud by letting you customise the volume",
    ),
    (
        "ForceOwnerCrown",
        "Force the owner crown next to usernames even if the server is large.",
    ),
    (
        "FriendInvites",
        "Create and manage friend invite links via slash commands (/create friend invite, /view friend invites, /revoke friend invites).",
    ),
    (
        "FullSearchContext",
        "Makes the message context menu in message search results have all options you'd expect",
    ),
    (
        "GameActivityToggle",
        "Adds a button next to the mic and deafen button to toggle game activity. Right click it to toggle Spotify activity.",
    ),
    (
        "GifPaste",
        "Makes picking a gif in the gif picker insert a link into the chatbox instead of instantly sending it",
    ),
    (
        "GreetStickerPicker",
        "Allows you to use any greet sticker instead of only the random one by right-clicking the 'Wave to say hi!' button",
    ),
    (
        "IgnoreActivities",
        "Ignore activities from showing up on your status ONLY. You can configure which ones are specifically ignored from the Registered Games and Activities tabs, or use the general settings below",
    ),
    ("iLoveSpam", "Do not hide messages from 'likely spammers'"),
    (
        "ImageLink",
        "Never hide image links in messages, even if it's the only content",
    ),
    (
        "ImplicitRelationships",
        "Shows your implicit relationships in the Friends tab.",
    ),
    (
        "IrcColors",
        "Makes username colors in chat unique, like in IRC clients",
    ),
    (
        "JumpToTop",
        "Adds a button to jump to the first message in a channel",
    ),
    (
        "KeepCurrentChannel",
        "Attempt to navigate to the channel you were in before switching accounts or loading Discord.",
    ),
    ("LoadingQuotes", "Replace Discords loading quotes"),
    (
        "MemberCount",
        "Shows the number of online members, total members, and users in voice channels on the server — in the member list and tooltip.",
    ),
    (
        "MentionAvatars",
        "Shows user avatars and role icons inside mentions",
    ),
    (
        "MessageClickActions",
        "Hold Backspace and click to delete, double click to edit/reply",
    ),
    (
        "MessageLatency",
        "Displays an indicator for messages that took ≥n seconds to send",
    ),
    (
        "MessageLinkEmbeds",
        "Adds a preview to messages that link another message",
    ),
    (
        "MoreQuickReactions",
        "Increases the number of reactions available in the Quick React hover menu",
    ),
    (
        "MusicRichPresence",
        "Rich Presence for Last.FM/Listenbrainz",
    ),
    (
        "MutedServersActivityBadge",
        "Keeps the servers activity badge visible even when server is muted.",
    ),
    ("MutualGroupDMs", "Shows mutual group dms in profiles"),
    (
        "NewGuildSettings",
        "Automatically mute new servers and change various other settings upon joining",
    ),
    (
        "NoBlockedMessages",
        "Hides all blocked/ignored messages from chat completely",
    ),
    (
        "NoDevtoolsWarning",
        "Disables the 'HOLD UP' banner in the console. As a side effect, also prevents Discord from hiding your token, which prevents random logouts.",
    ),
    ("NoF1", "Disables F1 help bind."),
    (
        "NoMaskedUrlPaste",
        "Pasting a link while having text selected will not paste as masked URL",
    ),
    (
        "NoMiddleClickPaste",
        "Disable Linux middle-click paste - Linux only",
    ),
    ("NoMosaic", "Removes Discord image mosaic"),
    (
        "NoOnboardingDelay",
        "Skips the slow and annoying onboarding delay",
    ),
    (
        "NoPendingCount",
        "Removes the ping count of incoming friend requests, message requests, and nitro offers.",
    ),
    (
        "NoProfileThemes",
        "Completely removes Nitro profile themes from everyone but yourself",
    ),
    ("NoReplyMention", "Disables reply pings by default"),
    (
        "NoServerEmojis",
        "Do not show server emojis in the autocomplete menu.",
    ),
    (
        "NoSystemBadge",
        "Disables the taskbar and system tray unread count badge.",
    ),
    (
        "NotificationVolume",
        "Save your ears and set a separate volume for notifications and in-app sounds",
    ),
    (
        "NoTrack",
        "Disable Discord's tracking (analytics/'science'), metrics and Sentry crash reporting",
    ),
    (
        "NoTypingAnimation",
        "Disables the CPU-intensive typing dots animation",
    ),
    (
        "NoUnblockToJump",
        "Allows you to jump to messages of blocked or ignored users and likely spammers without unblocking them",
    ),
    ("oneko", "cat follow mouse (real)"),
    (
        "OnePingPerDM",
        "If unread messages are sent by a user in DMs multiple times, you'll only receive one audio ping. Read the messages to reset the limit",
    ),
    (
        "OpenInApp",
        "Open links in their respective apps instead of your browser",
    ),
    (
        "OverrideForumDefaults",
        "Allows you to override default forum layout/sort order. you can still change it on a per-channel basis",
    ),
    (
        "PauseInvitesForever",
        "Brings back the option to pause invites indefinitely that stupit Discord removed.",
    ),
    (
        "PermissionFreeWill",
        "Disables the client-side restrictions for channel permission management.",
    ),
    (
        "PermissionsViewer",
        "View the permissions a user or channel has, and the roles of a server",
    ),
    (
        "petpet",
        "Adds a /petpet slash command to create headpet gifs from any image",
    ),
    (
        "PictureInPicture",
        "Adds picture in picture to videos (next to the Download button)",
    ),
    (
        "PinDMs",
        "Allows you to pin private channels to the top of your DM list. To pin/unpin or re-order pins, right click DMs",
    ),
    (
        "PlainFolderIcon",
        "Dont show the small guild icons in folders",
    ),
    (
        "PlatformIndicators",
        "Adds platform indicators (Desktop, Mobile, Web...) to users",
    ),
    (
        "PreviewMessage",
        "Lets you preview your message before sending it.",
    ),
    (
        "QuickMention",
        "Adds a quick mention button to the message actions bar",
    ),
    (
        "QuickReply",
        "Reply to (ctrl + up/down) and edit (ctrl + shift + up/down) messages via keybinds",
    ),
    (
        "ReactErrorDecoder",
        "Replaces \"Minified React Error\" with the actual error.",
    ),
    (
        "ReadAllNotificationsButton",
        "Read all server notifications with a single button click!",
    ),
    (
        "RelationshipNotifier",
        "Notifies you when a friend, group chat, or server removes you.",
    ),
    (
        "ReplaceGoogleSearch",
        "Replaces the Google search with different Engine(s)",
    ),
    (
        "ReplyTimestamp",
        "Shows a timestamp on replied-message previews",
    ),
    (
        "RevealAllSpoilers",
        "Reveal all spoilers in a message by Ctrl-clicking a spoiler, or in the chat with Ctrl+Shift-click",
    ),
    (
        "ReverseImageSearch",
        "Adds ImageSearch to image context menus",
    ),
    (
        "ReviewDB",
        "Review other users (Adds a new settings to profiles)",
    ),
    (
        "RoleColorEverywhere",
        "Adds the top role color anywhere possible",
    ),
    (
        "SecretRingToneEnabler",
        "Always play the secret version of the discord ringtone (except during special ringtone events)",
    ),
    (
        "SendTimestamps",
        "Send timestamps easily via chat box button & text shortcuts. Read the extended description!",
    ),
    ("ServerInfo", "Allows you to view info about a server"),
    (
        "ServerListIndicators",
        "Add online friend count or server count in the server list",
    ),
    (
        "ShikiCodeblocks",
        "Brings vscode-style codeblocks into Discord, powered by Shiki",
    ),
    (
        "ShowAllMessageButtons",
        "Always show all message buttons no matter if you are holding the shift key or not.",
    ),
    (
        "ShowConnections",
        "Show connected accounts in user popouts and the DM sidebar",
    ),
    (
        "ShowHiddenChannels",
        "Shows hidden channels. Discord heavily limited this functionality. More info in the plugin settings.",
    ),
    (
        "ShowHiddenThings",
        "Displays various hidden & moderator-only things regardless of permissions.",
    ),
    (
        "ShowMeYourName",
        "Display usernames next to nicks, or no nicks at all",
    ),
    (
        "ShowTimeoutDuration",
        "Shows how much longer a user's timeout will last, either in the timeout icon tooltip or next to it",
    ),
    (
        "SilentMessageToggle",
        "Adds a button to the chat bar to toggle sending a silent message.",
    ),
    ("SilentTyping", "Hide that you are typing"),
    (
        "SortFriendRequests",
        "Sorts friend requests by date of receipt",
    ),
    (
        "SpotifyControls",
        "Adds a Spotify player above the account panel",
    ),
    (
        "SpotifyCrack",
        "Free listen along, no auto-pausing in voice chat, and allows activity to continue playing when idling",
    ),
    (
        "SpotifyShareCommands",
        "Share your current Spotify track, album or artist via slash command (/track, /album, /artist)",
    ),
    (
        "StartupTimings",
        "Adds Startup Timings to the Settings menu",
    ),
    (
        "StickerPaste",
        "Makes picking a sticker in the sticker picker insert it into the chatbox instead of instantly sending",
    ),
    (
        "StreamerModeOnStream",
        "Automatically enables streamer mode when you start streaming in Discord",
    ),
    (
        "SuperReactionTweaks",
        "Customize the limit of Super Reactions playing at once, and super react by default",
    ),
    (
        "TextReplace",
        "Replace text in your messages. You can find pre-made rules in the #textreplace-rules channel in Vencord's Server",
    ),
    (
        "ThemeAttributes",
        "Adds data attributes to various elements for theming purposes",
    ),
    (
        "TypingIndicator",
        "Adds an indicator if someone is typing on a channel.",
    ),
    (
        "TypingTweaks",
        "Show avatars and role colours in the typing indicator",
    ),
    ("Unindent", "Trims leading indentation from codeblocks"),
    (
        "UnlockedAvatarZoom",
        "Allows you to zoom in further in the image crop tool when changing your avatar",
    ),
    (
        "UnsuppressEmbeds",
        "Allows you to unsuppress embeds in messages",
    ),
    (
        "UserMessagesPronouns",
        "Adds pronouns to chat user messages",
    ),
    (
        "UserVoiceShow",
        "Shows an indicator when a user is in a Voice Channel",
    ),
    (
        "USRBG",
        "Displays user banners from USRBG, allowing anyone to get a banner without Nitro",
    ),
    (
        "ValidReply",
        "Fixes \"Message could not be loaded\" upon hovering over the reply",
    ),
    (
        "ValidUser",
        "Fix mentions for unknown users showing up as '@unknown-user' (hover over a mention to fix it)",
    ),
    (
        "VcNarrator",
        "Announces when users join, leave, or move voice channels via narrator",
    ),
    (
        "VencordToolbox",
        "Adds a button to the titlebar that houses Vencord quick actions",
    ),
    (
        "ViewIcons",
        "Makes avatars and banners in user profiles clickable, adds View Icon/Banner/Avatar Decoration entries in the user, server and group channel context menu.",
    ),
    (
        "ViewRaw",
        "Copy and view the raw content/data of any message, channel or guild",
    ),
    (
        "VoiceChatDoubleClick",
        "Join voice chats via double click instead of single click",
    ),
    (
        "VoiceDownload",
        "Adds a download to voice messages. (Opens a new browser tab)",
    ),
    (
        "VoiceMessages",
        "Allows you to send voice messages like on mobile. To do so, right click the upload button and click Send Voice Message",
    ),
    (
        "VolumeBooster",
        "Allows you to set the user and stream volume above the default maximum",
    ),
    (
        "WhoReacted",
        "Renders the avatars of users who reacted to a message",
    ),
    (
        "XSOverlay",
        "Forwards discord notifications to XSOverlay, for easy viewing in VR",
    ),
];
