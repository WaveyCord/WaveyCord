// What the mock account sees: two people, one server, one direct message.
const EPOCH = 1420070400000n
let count = 0n
const snowflake = (time = Date.now()) => String(((BigInt(time) - EPOCH) << 22n) | (count++ & 0xfffn))
const minutes = n => Date.now() - n * 60000
const user = (id, name, more) => ({ id, username: name.toLowerCase(), global_name: name, discriminator: '0', avatar: null, public_flags: 0, bot: false, ...more })
const me = { ...user('1000000000000000001', 'Tester'), email: 'tester@example.invalid', verified: true, mfa_enabled: false, flags: 0, premium_type: 0, premium: false, phone: null, desktop: true, mobile: false, nsfw_allowed: true, purchased_flags: 0, banner: null, accent_color: null, bio: '', pronouns: '', premium_usage_flags: 0 }
const ada = user('1000000000000000002', 'Ada'), bob = user('1000000000000000003', 'Bob')
const guild = '2000000000000000001', owner = ada.id
const channel = (id, name, type, position, more) => ({ id, type, name, position, flags: 0, permission_overwrites: [], parent_id: null, topic: null, nsfw: false, rate_limit_per_user: 0, last_message_id: null, ...more })
const channels = [channel('2000000000000000010', 'Text Channels', 4, 0), channel('2000000000000000011', 'general', 0, 0, { parent_id: '2000000000000000010' }), channel('2000000000000000012', 'links', 0, 1, { parent_id: '2000000000000000010' })]
const dm = { id: '3000000000000000001', type: 1, recipient_ids: [bob.id], last_message_id: null, flags: 0, is_spam: false }
const member = (id, more) => ({ user_id: id, roles: [], nick: null, avatar: null, banner: null, joined_at: '2024-01-01T00:00:00.000000+00:00', premium_since: null, deaf: false, mute: false, pending: false, communication_disabled_until: null, flags: 0, ...more })
const messages = new Map()
const message = (channel_id, author, content, more) => {
  const time = more?.time ?? Date.now()
  const made = { id: snowflake(time), channel_id, type: 0, content, author, timestamp: new Date(time).toISOString(), edited_timestamp: null, tts: false, mention_everyone: false, mentions: [], mention_roles: [], attachments: [], embeds: [], components: [], pinned: false, flags: 0, ...more }
  delete made.time
  messages.set(channel_id, [...(messages.get(channel_id) ?? []), made])
  return made
}
const [, general, links] = channels
message(general.id, ada, 'Good morning', { time: minutes(30) })
message(general.id, bob, 'This one gets deleted', { time: minutes(20) })
message(general.id, ada, 'This one gets edited', { time: minutes(10) })
message(general.id, me, 'This one is mine', { time: minutes(5) })
message(links.id, ada, 'Read https://example.com/page?utm_source=test&keep=1', { time: minutes(4) })
message(dm.id, bob, 'Hello from a direct message', { time: minutes(3) })
for (const c of [...channels, dm]) c.last_message_id = messages.get(c.id)?.at(-1).id ?? null

// The account is one of those that may use Phoenix: `2026-11-phoenix-app-access` and
// `2026-12-phoenix-app-access-desktop`, by the murmur3 hash of their names, at variant 1.
const PHOENIX = [[437195989, 1], [3746822912, 1]]

const ready = () => ({
  v: 9, user: me, users: [ada, bob], session_id: 'harness', session_type: 'normal', static_client_session_id: 'harness', auth_session_id_hash: 'aGFybmVzcw==', resume_gateway_url: 'wss://gateway.discord.gg', _trace: ['harness'], api_code_version: 1,
  guilds: [{
    id: guild, version: Date.now(), data_mode: 'full', lazy: true, large: false, member_count: 3, premium_subscription_count: 0, joined_at: '2024-01-01T00:00:00.000000+00:00',
    properties: { id: guild, name: 'Test Server', owner_id: owner, icon: null, splash: null, banner: null, description: null, features: [], preferred_locale: 'en-US', verification_level: 0, default_message_notifications: 0, explicit_content_filter: 0, mfa_level: 0, nsfw: false, nsfw_level: 0, premium_tier: 0, premium_progress_bar_enabled: false, system_channel_id: null, system_channel_flags: 0, rules_channel_id: null, public_updates_channel_id: null, safety_alerts_channel_id: null, afk_channel_id: null, afk_timeout: 300, vanity_url_code: null, max_members: 500000, max_video_channel_users: 25, max_stage_video_channel_users: 50, application_id: null, discovery_splash: null, home_header: null, hub_type: null, latest_onboarding_question_id: null, inventory_settings: null, incidents_data: null, clan: null },
    roles: [{ id: guild, name: '@everyone', permissions: '2248473465835073', position: 0, color: 0, colors: { primary_color: 0, secondary_color: null, tertiary_color: null }, hoist: false, managed: false, mentionable: false, icon: null, unicode_emoji: null, flags: 0 }],
    channels, threads: [], emojis: [], stickers: [], stage_instances: [], guild_scheduled_events: [], application_command_counts: {}, activity_instances: [], soundboard_sounds: [],
  }],
  merged_members: [[member(me.id)]], private_channels: [dm], relationships: [{ id: bob.id, user_id: bob.id, type: 1, nickname: null, since: '2024-01-01T00:00:00.000000+00:00', is_spam_request: false, user_ignored: false }],
  read_state: { version: 1, partial: false, entries: [...channels.slice(1), dm].map(c => ({ id: c.id, last_message_id: c.last_message_id, mention_count: 0, flags: 0, last_viewed: null, last_pin_timestamp: '1970-01-01T00:00:00+00:00' })) },
  user_guild_settings: { version: 0, partial: false, entries: [] }, user_settings_proto: '', guild_join_requests: [], connected_accounts: [], pending_payments: [], sessions: [{ session_id: 'harness', status: 'online', client_info: { client: 'desktop', os: 'linux', version: 0 }, activities: [], active: true }],
  experiments: [], guild_experiments: [], apex_experiments: { assignments: { 1: { [me.id]: { assignments: PHOENIX } } } }, analytics_token: '', geo_ordered_rtc_regions: [], country_code: 'US', friend_suggestion_count: 0, consents: { personalization: { consented: false } }, tutorial: null, tos: { unaccepted: false }, broadcaster_user_ids: [], notification_settings: { flags: 0 }, explicit_content_scan_version: 2, notes: {}, feature_settings: {}, game_relationships: [], linked_users: [], av_sf_protocol_floor: -1,
})
const presence = (id, status, client_status) => ({ user: { id }, user_id: id, status, client_status, activities: [], processed_at_timestamp: 0 })
const people = [presence(ada.id, 'online', { mobile: 'online' }), presence(bob.id, 'idle', { desktop: 'idle' })]
const supplement = () => ({ merged_presences: { guilds: [people], friends: [people[1]] }, merged_members: [[member(ada.id), member(bob.id)]], lazy_private_channels: [], disclose: [], guilds: [{ id: guild, voice_states: [], embedded_activities: [] }], game_invites: [] })
module.exports = { me, ada, bob, guild, general, links, dm, messages, message, ready, supplement, token: Buffer.from(me.id).toString('base64url') + '.harness.' + 'x'.repeat(38) }
