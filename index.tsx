import { findGroupChildrenByChildId } from "@api/ContextMenu";
import { Button } from "@components/Button";
import ErrorBoundary from "@components/ErrorBoundary";
import { Flex } from "@components/Flex";
import { FormSwitch } from "@components/FormSwitch";
import { Paragraph } from "@components/Paragraph";
import { Logger } from "@utils/Logger";
import definePlugin from "@utils/types";
import type { Channel, Guild, RenderModalProps, Role } from "@vencord/discord-types";
import { ChannelType, PermissionOverwriteType } from "@vencord/discord-types/enums";
import { ChannelStore, Constants, GuildMemberStore, GuildRoleStore, GuildStore, IconUtils, Menu, Modal, openModal, PermissionsBits, PermissionStore, RestAPI, SearchableSelect, showToast, TextInput, useRef, useState } from "@webpack/common";

const logger = new Logger("ServerCloner");

const MAX_RATE_LIMIT_SECONDS = 60;
const MAX_BITRATES = [96_000, 128_000, 256_000, 384_000];

const CLONEABLE_TYPES: ChannelType[] = [
    ChannelType.GUILD_CATEGORY,
    ChannelType.GUILD_TEXT,
    ChannelType.GUILD_VOICE,
    ChannelType.GUILD_ANNOUNCEMENT,
    ChannelType.GUILD_STAGE_VOICE,
    ChannelType.GUILD_FORUM,
    ChannelType.GUILD_MEDIA
];

const NON_COMMUNITY_TYPES: Partial<Record<ChannelType, ChannelType>> = {
    [ChannelType.GUILD_ANNOUNCEMENT]: ChannelType.GUILD_TEXT,
    [ChannelType.GUILD_STAGE_VOICE]: ChannelType.GUILD_VOICE,
    [ChannelType.GUILD_MEDIA]: ChannelType.GUILD_FORUM
};

const OPTIONS = {
    name: { title: "Name", description: "The server name." },
    icon: { title: "Icon", description: "The server icon. Animated icons are copied as a still image." },
    roles: { title: "Roles", description: "Names, colors, order and permissions. Bot roles are skipped." },
    channels: { title: "Channels", description: "Categories and channels with their settings, without messages." },
    permissions: { title: "Channel Permissions", description: "Who can see and use each channel. Needs roles and channels." }
};

type OptionKey = keyof typeof OPTIONS;
type CloneOptions = Record<OptionKey, boolean>;

interface RestError {
    status?: number;
    body?: { message?: string; retry_after?: number; };
}

async function request(method: "post" | "patch", url: string, body: Record<string, unknown>) {
    while (true) {
        try {
            return (await RestAPI[method]({ url, body })).body;
        } catch (error) {
            const { status, body: response } = error as RestError;
            if (status !== 429 || (response?.retry_after ?? 0) > MAX_RATE_LIMIT_SECONDS) throw error;
        }
    }
}

async function getIcon({ id, icon }: Guild) {
    const url = icon && IconUtils.getGuildIconURL({ id, icon, size: 512 });
    if (!url) return;

    const response = await fetch(url.replace(/\.\w+(?=\?|$)/, ".png"));
    if (!response.ok) throw new Error("Could not download the server icon.");
    const blob = await response.blob();

    return new Promise<string>((resolve, reject) => {
        const reader = new FileReader();
        reader.onload = () => resolve(reader.result as string);
        reader.onerror = () => reject(reader.error);
        reader.readAsDataURL(blob);
    });
}

const getRoles = (guildId: string) => GuildRoleStore.getSortedRoles(guildId).filter(role => !role.managed && role.id !== guildId);

const getChannels = (guildId: string) => Object.values(ChannelStore.getMutableGuildChannelsForGuild(guildId))
    .filter(channel => CLONEABLE_TYPES.includes(channel.type))
    .sort((a, b) => Number(b.isCategory()) - Number(a.isCategory()) || a.position - b.position);

const toRoleBody = ({ name, color, hoist, mentionable, permissions }: Role) => ({
    name,
    color,
    hoist,
    mentionable,
    permissions: String(permissions)
});

function toChannelBody(channel: Channel, options: CloneOptions, roleIds: Map<string, string>, channelIds: Map<string, string>, target?: Guild) {
    const type = target?.features.has("COMMUNITY") ? channel.type : NON_COMMUNITY_TYPES[channel.type] ?? channel.type;

    return {
        type,
        name: channel.name,
        parent_id: channelIds.get(channel.parent_id),
        nsfw: channel.nsfw,
        topic: channel.topic || undefined,
        rate_limit_per_user: channel.rateLimitPerUser || undefined,
        default_auto_archive_duration: channel.defaultAutoArchiveDuration,
        default_thread_rate_limit_per_user: channel.defaultThreadRateLimitPerUser,
        permission_overwrites: options.permissions
            ? Object.values(channel.permissionOverwrites).flatMap(({ id, type, allow, deny }) => {
                const newId = type === PermissionOverwriteType.ROLE
                    ? roleIds.get(id)
                    : target && GuildMemberStore.isMember(target.id, id) ? id : undefined;
                return newId ? [{ id: newId, type, allow: String(allow), deny: String(deny) }] : [];
            })
            : [],
        ...(channel.isGuildVocal() && {
            bitrate: Math.min(channel.bitrate, MAX_BITRATES[target?.premiumTier ?? 0]),
            user_limit: type === ChannelType.GUILD_VOICE ? Math.min(channel.userLimit, 99) : channel.userLimit,
            rtc_region: channel.rtcRegion,
            video_quality_mode: channel.videoQualityMode
        }),
        ...(channel.isForumLikeChannel() && {
            available_tags: channel.availableTags?.map(({ name, moderated, emojiId, emojiName }) => ({
                name,
                moderated,
                emoji_name: emojiId ? null : emojiName
            })),
            default_sort_order: channel.defaultSortOrder,
            default_forum_layout: channel.defaultForumLayout
        })
    };
}

async function cloneToNewServer(source: Guild, name: string, options: CloneOptions) {
    const roles = getRoles(source.id).reverse();
    const channels = getChannels(source.id);
    const roleIds = new Map([source.id, ...roles.map(role => role.id)].map((id, index) => [id, String(index)]));
    const channelIds = new Map(channels.map(({ id }, index) => [id, String(index + 1)]));

    await request("post", Constants.Endpoints.GUILDS, {
        name,
        icon: options.icon ? await getIcon(source) : undefined,
        roles: options.roles
            ? [GuildRoleStore.getEveryoneRole(source), ...roles].map(role => ({ id: roleIds.get(role.id), ...toRoleBody(role) }))
            : undefined,
        channels: options.channels
            ? channels.map(channel => ({ id: channelIds.get(channel.id), ...toChannelBody(channel, options, roleIds, channelIds) }))
            : []
    });

    return 0;
}

async function cloneToServer(source: Guild, target: Guild, options: CloneOptions, onProgress: (done: number, total: number) => boolean) {
    const { GUILD, GUILD_ROLE, GUILD_ROLES, GUILD_CHANNELS } = Constants.Endpoints;
    const roleIds = new Map([[source.id, target.id]]);
    const channelIds = new Map<string, string>();
    const steps: (() => Promise<unknown>)[] = [];

    if (options.name || options.icon) steps.push(async () => request("patch", GUILD(target.id), {
        name: options.name ? source.name : undefined,
        icon: options.icon ? await getIcon(source) : undefined
    }));

    if (options.roles) {
        steps.push(() => request("patch", GUILD_ROLE(target.id, target.id), {
            permissions: String(GuildRoleStore.getEveryoneRole(source).permissions)
        }));
        for (const role of getRoles(source.id)) steps.push(async () => {
            const { id } = await request("post", GUILD_ROLES(target.id), toRoleBody(role));
            roleIds.set(role.id, id);
        });
    }

    if (options.channels) for (const channel of getChannels(source.id)) steps.push(async () => {
        const { id } = await request("post", GUILD_CHANNELS(target.id), toChannelBody(channel, options, roleIds, channelIds, target));
        channelIds.set(channel.id, id);
    });

    let failed = 0;
    for (const [index, step] of steps.entries()) {
        if (!onProgress(index, steps.length)) break;
        try {
            await step();
        } catch (error) {
            if ((error as RestError).status === 429) throw error;
            logger.error("Failed to copy one item", error);
            failed++;
        }
    }

    return failed;
}

const CloneModal = ErrorBoundary.wrap(({ source, ...props }: RenderModalProps & { source: Guild; }) => {
    const [targetId, setTargetId] = useState<string | null>(null);
    const [newName, setNewName] = useState("");
    const [options, setOptions] = useState<CloneOptions>({ name: true, icon: true, roles: true, channels: true, permissions: true });
    const [progress, setProgress] = useState<string | null>(null);
    const [error, setError] = useState<string | null>(null);
    const stopped = useRef(false);

    const running = progress !== null;
    const target = targetId ? GuildStore.getGuild(targetId) : null;
    const canCopyPermissions = options.roles && options.channels;
    const name = options.name ? source.name : newName.trim();
    const canStart = target ? Object.values(options).some(Boolean) : name.length >= 2;

    const servers = GuildStore.getGuildsArray()
        .filter(guild => guild.id !== source.id && PermissionStore.can(PermissionsBits.ADMINISTRATOR, guild))
        .map(guild => ({ label: guild.name, value: guild.id }));

    function selectTarget(id: string | null) {
        setTargetId(id);
        setOptions({ ...options, name: !id, icon: !id });
    }

    async function start() {
        stopped.current = false;
        setError(null);
        setProgress("Copying...");

        try {
            const selected = { ...options, permissions: options.permissions && canCopyPermissions };
            const failed = target
                ? await cloneToServer(source, target, selected, (done, total) => {
                    setProgress(`Copying... ${done} of ${total}`);
                    return !stopped.current;
                })
                : await cloneToNewServer(source, name, selected);

            if (stopped.current) showToast({ text: "Stopped. Everything copied so far stays in the server.", variant: "default" });
            else if (failed) showToast({ text: `Finished, but ${failed} could not be copied.`, variant: "critical" });
            else showToast({ text: "Server copied.", variant: "success" });
            props.onClose();
        } catch (error) {
            logger.error("Failed to clone server", error);
            const { status, body } = error as RestError;
            setError(status === 429
                ? "Discord is rate limiting you. Wait a while and try again."
                : body?.message ?? (error instanceof Error ? error.message : "Could not copy the server."));
        }

        setProgress(null);
    }

    return (
        <Modal
            {...props}
            title={`Copy ${source.name}`}
            size="md"
            notice={error ? { message: error, type: "critical" } : undefined}
            actions={[
                running && target
                    ? { text: "Stop", variant: "critical-primary", onClick: () => { stopped.current = true; } }
                    : { text: "Cancel", variant: "secondary", onClick: props.onClose, disabled: running },
                { text: "Copy", variant: "primary", onClick: start, loading: running, disabled: running || !canStart }
            ]}
        >
            <Flex flexDirection="column" gap="12px">
                <Paragraph size="md" weight="semibold">Where should it go?</Paragraph>
                <Button variant={target ? "secondary" : "primary"} disabled={running} onClick={() => selectTarget(null)}>
                    New Server
                </Button>
                <SearchableSelect
                    placeholder="Or pick a server you manage"
                    options={servers}
                    value={targetId}
                    isDisabled={running}
                    maxVisibleItems={6}
                    closeOnSelect
                    onChange={selectTarget}
                />
                {target && <Paragraph>
                    This adds to what is already in {target.name} and deletes nothing. Copying roles also changes its everyone permissions.
                </Paragraph>}

                <Paragraph size="md" weight="semibold">What should be copied?</Paragraph>
                {(Object.keys(OPTIONS) as OptionKey[]).map(key => {
                    const unavailable = key === "permissions" && !canCopyPermissions;
                    return (
                        <FormSwitch
                            key={key}
                            {...OPTIONS[key]}
                            value={options[key] && !unavailable}
                            disabled={running || unavailable}
                            onChange={value => setOptions({ ...options, [key]: value })}
                            hideBorder
                        />
                    );
                })}
                {!target && !options.name && <TextInput
                    placeholder="New server name"
                    value={newName}
                    maxLength={100}
                    disabled={running}
                    onChange={setNewName}
                />}
                {running && <Paragraph>{progress}</Paragraph>}
            </Flex>
        </Modal>
    );
}, { noop: true });

export default definePlugin({
    name: "ServerCloner",
    description: "Right click a server to copy its name, icon, roles, channels and permissions to a new server or one you manage.",
    authors: [{ name: "LNTR612", id: 780385670183125034n }],
    enabledByDefault: true,

    contextMenus: {
        "guild-context"(children, { guild }: { guild?: Guild; }) {
            if (!guild) return;

            (findGroupChildrenByChildId("privacy", children) ?? children).push(
                <Menu.MenuItem
                    id="vc-clone-server"
                    label="Copy Server"
                    action={() => openModal(props => <CloneModal {...props} source={guild} />)}
                />
            );
        }
    }
});
