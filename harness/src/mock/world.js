const DISCORD_EPOCH = 1_420_070_400_000n;

// Experiments enabling Phoenix desktop access (murmur3 hash -> treatment 1).
const PHOENIX_EXPERIMENT_ASSIGNMENTS = [
  [437_195_989, 1],
  [3_746_822_912, 1],
];

const DEFAULT_JOINED_AT = '2024-01-01T00:00:00.000000+00:00';
const DEFAULT_EVERYONE_PERMISSIONS = '2248473465835073';

function createSnowflakeGenerator() {
  let sequence = 0n;
  return (timestampMs = Date.now()) => {
    const id = ((BigInt(timestampMs) - DISCORD_EPOCH) << 22n) | (sequence++ & 0xfffn);
    return String(id);
  };
}

function makeUser(id, name, overrides = {}) {
  return {
    id,
    username: name.toLowerCase(),
    global_name: name,
    discriminator: '0',
    avatar: null,
    public_flags: 0,
    bot: false,
    ...overrides,
  };
}

function makeChannel(id, name, type, position, overrides = {}) {
  return {
    id,
    type,
    name,
    position,
    flags: 0,
    permission_overwrites: [],
    parent_id: null,
    topic: null,
    nsfw: false,
    rate_limit_per_user: 0,
    last_message_id: null,
    ...overrides,
  };
}

function makeMember(userId, overrides = {}) {
  return {
    user_id: userId,
    roles: [],
    nick: null,
    avatar: null,
    banner: null,
    joined_at: DEFAULT_JOINED_AT,
    premium_since: null,
    deaf: false,
    mute: false,
    pending: false,
    communication_disabled_until: null,
    flags: 0,
    ...overrides,
  };
}

function makePresence(userId, status, clientStatus) {
  return {
    user: { id: userId },
    user_id: userId,
    status,
    client_status: clientStatus,
    activities: [],
    processed_at_timestamp: 0,
  };
}

export function createWorld(nowMs = Date.now()) {
  const nextSnowflake = createSnowflakeGenerator();
  const minutesAgo = minutes => nowMs - minutes * 60_000;

  const me = {
    ...makeUser('1000000000000000001', 'Tester'),
    email: 'tester@example.invalid',
    verified: true,
    mfa_enabled: false,
    flags: 0,
    premium_type: 0,
    premium: false,
    phone: null,
    desktop: true,
    mobile: false,
    nsfw_allowed: true,
    purchased_flags: 0,
    banner: null,
    accent_color: null,
    bio: '',
    pronouns: '',
    premium_usage_flags: 0,
  };

  const ada = makeUser('1000000000000000002', 'Ada');
  const bob = makeUser('1000000000000000003', 'Bob');

  const guildId = '2000000000000000001';
  const ownerId = ada.id;

  const category = makeChannel('2000000000000000010', 'Text Channels', 4, 0);
  const general = makeChannel('2000000000000000011', 'general', 0, 0, {
    parent_id: category.id,
  });
  const links = makeChannel('2000000000000000012', 'links', 0, 1, {
    parent_id: category.id,
  });
  const channels = [category, general, links];

  const dm = {
    id: '3000000000000000001',
    type: 1,
    recipient_ids: [bob.id],
    last_message_id: null,
    flags: 0,
    is_spam: false,
  };

  const messages = new Map();

  function addMessage(channelId, author, content, overrides = {}) {
    const { time, ...rest } = overrides;
    const timestampMs = time ?? Date.now();
    const record = {
      id: nextSnowflake(timestampMs),
      channel_id: channelId,
      type: 0,
      content,
      author,
      timestamp: new Date(timestampMs).toISOString(),
      edited_timestamp: null,
      tts: false,
      mention_everyone: false,
      mentions: [],
      mention_roles: [],
      attachments: [],
      embeds: [],
      components: [],
      pinned: false,
      flags: 0,
      ...rest,
    };

    const existing = messages.get(channelId) ?? [];
    messages.set(channelId, [...existing, record]);
    return record;
  }

  addMessage(general.id, ada, 'Good morning', { time: minutesAgo(30) });
  addMessage(general.id, bob, 'This one gets deleted', { time: minutesAgo(20) });
  addMessage(general.id, ada, 'This one gets edited', { time: minutesAgo(10) });
  addMessage(general.id, me, 'This one is mine', { time: minutesAgo(5) });
  addMessage(links.id, ada, 'Read https://example.com/page?utm_source=test&keep=1', {
    time: minutesAgo(4),
  });
  addMessage(dm.id, bob, 'Hello from a direct message', { time: minutesAgo(3) });

  for (const ch of [...channels, dm]) {
    ch.last_message_id = messages.get(ch.id)?.at(-1)?.id ?? null;
  }

  const presences = [
    makePresence(ada.id, 'online', { mobile: 'online' }),
    makePresence(bob.id, 'idle', { desktop: 'idle' }),
  ];

  const token = `${Buffer.from(me.id).toString('base64url')}.harness.${'x'.repeat(38)}`;

  function buildReady() {
    return {
      v: 9,
      user: me,
      users: [ada, bob],
      session_id: 'harness',
      session_type: 'normal',
      static_client_session_id: 'harness',
      auth_session_id_hash: 'aGFybmVzcw==',
      resume_gateway_url: 'wss://gateway.discord.gg',
      _trace: ['harness'],
      api_code_version: 1,
      guilds: [
        {
          id: guildId,
          version: Date.now(),
          data_mode: 'full',
          lazy: true,
          large: false,
          member_count: 3,
          premium_subscription_count: 0,
          joined_at: DEFAULT_JOINED_AT,
          properties: {
            id: guildId,
            name: 'Test Server',
            owner_id: ownerId,
            icon: null,
            splash: null,
            banner: null,
            description: null,
            features: [],
            preferred_locale: 'en-US',
            verification_level: 0,
            default_message_notifications: 0,
            explicit_content_filter: 0,
            mfa_level: 0,
            nsfw: false,
            nsfw_level: 0,
            premium_tier: 0,
            premium_progress_bar_enabled: false,
            system_channel_id: null,
            system_channel_flags: 0,
            rules_channel_id: null,
            public_updates_channel_id: null,
            safety_alerts_channel_id: null,
            afk_channel_id: null,
            afk_timeout: 300,
            vanity_url_code: null,
            max_members: 500_000,
            max_video_channel_users: 25,
            max_stage_video_channel_users: 50,
            application_id: null,
            discovery_splash: null,
            home_header: null,
            hub_type: null,
            latest_onboarding_question_id: null,
            inventory_settings: null,
            incidents_data: null,
            clan: null,
          },
          roles: [
            {
              id: guildId,
              name: '@everyone',
              permissions: DEFAULT_EVERYONE_PERMISSIONS,
              position: 0,
              color: 0,
              colors: {
                primary_color: 0,
                secondary_color: null,
                tertiary_color: null,
              },
              hoist: false,
              managed: false,
              mentionable: false,
              icon: null,
              unicode_emoji: null,
              flags: 0,
            },
          ],
          channels,
          threads: [],
          emojis: [],
          stickers: [],
          stage_instances: [],
          guild_scheduled_events: [],
          application_command_counts: {},
          activity_instances: [],
          soundboard_sounds: [],
        },
      ],
      merged_members: [[makeMember(me.id)]],
      private_channels: [dm],
      relationships: [
        {
          id: bob.id,
          user_id: bob.id,
          type: 1,
          nickname: null,
          since: DEFAULT_JOINED_AT,
          is_spam_request: false,
          user_ignored: false,
        },
      ],
      read_state: {
        version: 1,
        partial: false,
        entries: [...channels.slice(1), dm].map(ch => ({
          id: ch.id,
          last_message_id: ch.last_message_id,
          mention_count: 0,
          flags: 0,
          last_viewed: null,
          last_pin_timestamp: '1970-01-01T00:00:00+00:00',
        })),
      },
      user_guild_settings: { version: 0, partial: false, entries: [] },
      user_settings_proto: '',
      guild_join_requests: [],
      connected_accounts: [],
      pending_payments: [],
      sessions: [
        {
          session_id: 'harness',
          status: 'online',
          client_info: { client: 'desktop', os: 'linux', version: 0 },
          activities: [],
          active: true,
        },
      ],
      experiments: [],
      guild_experiments: [],
      apex_experiments: {
        assignments: {
          1: {
            [me.id]: { assignments: PHOENIX_EXPERIMENT_ASSIGNMENTS },
          },
        },
      },
      analytics_token: '',
      geo_ordered_rtc_regions: [],
      country_code: 'US',
      friend_suggestion_count: 0,
      consents: { personalization: { consented: false } },
      tutorial: null,
      tos: { unaccepted: false },
      broadcaster_user_ids: [],
      notification_settings: { flags: 0 },
      explicit_content_scan_version: 2,
      notes: {},
      feature_settings: {},
      game_relationships: [],
      linked_users: [],
      av_sf_protocol_floor: -1,
    };
  }

  function buildReadySupplemental() {
    return {
      merged_presences: {
        guilds: [presences],
        friends: [presences[1]],
      },
      merged_members: [[makeMember(ada.id), makeMember(bob.id)]],
      lazy_private_channels: [],
      disclose: [],
      guilds: [{ id: guildId, voice_states: [], embedded_activities: [] }],
      game_invites: [],
    };
  }

  function toSnapshot() {
    return {
      me,
      ada,
      bob,
      guild: guildId,
      general,
      links,
      dm,
      token,
      messages: Object.fromEntries(messages),
    };
  }

  return {
    me,
    ada,
    bob,
    guild: guildId,
    general,
    links,
    dm,
    messages,
    token,
    addMessage,
    buildReady,
    buildReadySupplemental,
    toSnapshot,
  };
}
