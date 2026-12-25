use std::{
   cell::{
      Cell,
      RefCell,
   },
   cmp::Reverse,
   collections::{
      BTreeSet,
      HashMap,
   },
   iter,
   rc::Rc,
};

use base64::{
   Engine,
   engine::general_purpose::STANDARD,
};
use exports::sunbird::plugin::ui_handler::Event;
use sunbird::plugin::{
   discord::get,
   discord_write::{
      Write,
      WriteMethod,
      send,
   },
   host::sleep,
   http::{
      Method,
      Request,
      fetch,
   },
   json::Value,
   log::{
      Level,
      write,
   },
   stores::{
      Cell as Column,
      sql,
   },
   types::Place,
   ui::{
      Action,
      Align,
      Button,
      ButtonStyle,
      Choice,
      Component,
      Dialog,
      DialogSize,
      Input,
      InputStyle,
      MenuAction,
      MenuSide,
      MenuTarget,
      Mounted,
      Node,
      Select,
      SelectEntry,
      Space,
      Stack,
      Text,
      TextStyle,
      Toggle,
      UiError,
      add_menu_action,
      open_dialog,
      toast,
   },
};
use sunbird_sdk::MenuRow;

const ADMINISTRATOR: u64 = 1 << 3;
const MAX_RATE_LIMIT_SECONDS: f64 = 60.0;
const MAX_BITRATES: [u32; 4] = [96_000, 128_000, 256_000, 384_000];
const MAX_VOICE_USERS: u32 = 99;
const NEW_SERVER: &str = "new";

const TEXT: u8 = 0;
const VOICE: u8 = 2;
const CATEGORY: u8 = 4;
const ANNOUNCEMENT: u8 = 5;
const STAGE: u8 = 13;
const FORUM: u8 = 15;
const MEDIA: u8 = 16;
const ROLE_OVERWRITE: u8 = 0;

#[derive(Clone, Copy, PartialEq, Eq, sunbird_sdk::Tag)]
enum Hook {
   Menu,
   Dialog,
   Target,
   Name,
   Icon,
   Roles,
   Channels,
   Permissions,
   NewName,
   Cancel,
   Copy,
}

const OPTIONS: [(Hook, &str, &str); 5] = [
   (Hook::Name, "Name", "The server name."),
   (
      Hook::Icon,
      "Icon",
      "The server icon. Animated icons are copied as a still image.",
   ),
   (
      Hook::Roles,
      "Roles",
      "Names, colors, order and permissions. Bot roles are skipped.",
   ),
   (
      Hook::Channels,
      "Channels",
      "Categories and channels with their settings, without messages.",
   ),
   (
      Hook::Permissions,
      "Channel Permissions",
      "Who can see and use each channel. Needs roles and channels.",
   ),
];

#[derive(sunbird_sdk::FromJson)]
struct Listed {
   id:          u64,
   name:        String,
   permissions: u64,
}

#[derive(sunbird_sdk::FromJson)]
struct Server {
   icon:         Option<String>,
   #[json(default)]
   features:     Vec<String>,
   #[json(default)]
   premium_tier: usize,
   roles:        Vec<Role>,
}

#[derive(sunbird_sdk::FromJson)]
struct Role {
   id:          u64,
   name:        String,
   color:       u32,
   hoist:       bool,
   mentionable: bool,
   permissions: String,
   position:    i64,
   #[json(default)]
   managed:     bool,
}

#[derive(sunbird_sdk::FromJson)]
struct Channel {
   id:                                 u64,
   #[json(rename = "type")]
   kind:                               u8,
   name:                               String,
   position:                           i64,
   parent_id:                          Option<u64>,
   #[json(default)]
   permission_overwrites:              Vec<Overwrite>,
   nsfw:                               Option<bool>,
   topic:                              Option<String>,
   rate_limit_per_user:                Option<u32>,
   default_auto_archive_duration:      Option<u32>,
   default_thread_rate_limit_per_user: Option<u32>,
   bitrate:                            Option<u32>,
   user_limit:                         Option<u32>,
   rtc_region:                         Option<String>,
   video_quality_mode:                 Option<u8>,
   available_tags:                     Option<Vec<ForumTag>>,
   default_sort_order:                 Option<u8>,
   default_forum_layout:               Option<u8>,
}

#[derive(sunbird_sdk::FromJson)]
struct Overwrite {
   id:    u64,
   #[json(rename = "type")]
   kind:  u8,
   allow: String,
   deny:  String,
}

#[derive(sunbird_sdk::FromJson)]
struct ForumTag {
   name:       String,
   #[json(default)]
   moderated:  bool,
   emoji_id:   Option<u64>,
   emoji_name: Option<String>,
}

#[derive(sunbird_sdk::ToJson)]
struct ServerBody {
   #[json(skip_if_none)]
   name:     Option<String>,
   #[json(skip_if_none)]
   icon:     Option<String>,
   #[json(skip_if_none)]
   roles:    Option<Vec<RoleBody>>,
   #[json(skip_if_none)]
   channels: Option<Vec<ChannelBody>>,
}

#[derive(sunbird_sdk::ToJson)]
struct EveryoneBody {
   permissions: String,
}

#[derive(sunbird_sdk::ToJson)]
struct RoleBody {
   #[json(skip_if_none)]
   id:          Option<String>,
   name:        String,
   color:       u32,
   hoist:       bool,
   mentionable: bool,
   permissions: String,
}

#[derive(sunbird_sdk::ToJson)]
struct ChannelBody {
   #[json(skip_if_none)]
   id:                                 Option<String>,
   #[json(rename = "type")]
   kind:                               u8,
   name:                               String,
   #[json(skip_if_none)]
   parent_id:                          Option<String>,
   permission_overwrites:              Vec<OverwriteBody>,
   #[json(skip_if_none)]
   nsfw:                               Option<bool>,
   #[json(skip_if_none)]
   topic:                              Option<String>,
   #[json(skip_if_none)]
   rate_limit_per_user:                Option<u32>,
   #[json(skip_if_none)]
   default_auto_archive_duration:      Option<u32>,
   #[json(skip_if_none)]
   default_thread_rate_limit_per_user: Option<u32>,
   #[json(skip_if_none)]
   bitrate:                            Option<u32>,
   #[json(skip_if_none)]
   user_limit:                         Option<u32>,
   #[json(skip_if_none)]
   rtc_region:                         Option<String>,
   #[json(skip_if_none)]
   video_quality_mode:                 Option<u8>,
   #[json(skip_if_none)]
   available_tags:                     Option<Vec<ForumTagBody>>,
   #[json(skip_if_none)]
   default_sort_order:                 Option<u8>,
   #[json(skip_if_none)]
   default_forum_layout:               Option<u8>,
}

#[derive(sunbird_sdk::ToJson)]
struct OverwriteBody {
   id:    String,
   #[json(rename = "type")]
   kind:  u8,
   allow: String,
   deny:  String,
}

#[derive(sunbird_sdk::ToJson)]
struct ForumTagBody {
   name:       String,
   moderated:  bool,
   emoji_name: Option<String>,
}

enum Failure {
   RateLimited,
   Stopped,
   Refused(String),
}

impl From<Failure> for String {
   fn from(failure: Failure) -> Self {
      match failure {
         Failure::RateLimited => {
            "Discord is rate limiting you. Wait a while and try again.".to_owned()
         },
         Failure::Stopped => "Stopped. Everything copied so far stays in the server.".to_owned(),
         Failure::Refused(reason) => reason,
      }
   }
}

async fn request(
   method: Option<WriteMethod>,
   path: &str,
   body: Option<String>,
   stopped: &Cell<bool>,
) -> Result<Option<Value>, Failure> {
   loop {
      if stopped.get() {
         return Err(Failure::Stopped);
      }
      let sent = match method {
         Some(method) => {
            send(Write {
               method,
               path: path.to_owned(),
               body: body.clone(),
            })
            .await
         },
         None => get(path.to_owned()).await,
      };
      let response = sent
         .map_err(|err| Failure::Refused(format!("Could not reach Discord ({}).", err.name())))?;
      let reply = Value::parse(&response.body);
      let field = |key: &str| reply.as_ref()?.get(key);
      match response.status {
         200..300 => return Ok(reply),
         429 => {
            let seconds = field("retry_after")
               .and_then(|after| after.number())
               .filter(|after| (0.0..=MAX_RATE_LIMIT_SECONDS).contains(after))
               .ok_or(Failure::RateLimited)?;
            sleep((seconds * 1000.0).ceil() as u32).await;
         },
         status => {
            return Err(Failure::Refused(
               field("message")
                  .and_then(|message| message.text())
                  .unwrap_or_else(|| format!("Discord refused with HTTP {status}.")),
            ));
         },
      }
   }
}

async fn read<T: FromJson>(path: &str, stopped: &Cell<bool>) -> Result<T, Failure> {
   request(None, path, None, stopped)
      .await?
      .and_then(T::from_json)
      .ok_or_else(|| Failure::Refused("Discord sent an answer that could not be read.".to_owned()))
}

async fn download_icon(server: u64, hash: &str) -> Result<String, Failure> {
   let response = fetch(Request {
      method:  Method::Get,
      url:     format!("https://cdn.discordapp.com/icons/{server}/{hash}.png?size=512"),
      headers: Vec::new(),
      body:    None,
   })
   .await;
   match response {
      Ok(response) if response.status == 200 => {
         Ok(format!(
            "data:image/png;base64,{}",
            STANDARD.encode(&response.body)
         ))
      },
      _ => {
         Err(Failure::Refused(
            "Could not download the server icon.".to_owned(),
         ))
      },
   }
}

async fn known_members(server: u64, channels: &[Channel]) -> BTreeSet<u64> {
   let keys = channels
      .iter()
      .flat_map(|channel| &channel.permission_overwrites)
      .filter(|overwrite| overwrite.kind != ROLE_OVERWRITE)
      .map(|overwrite| format!("{server:020}:{:020}", overwrite.id))
      .collect::<BTreeSet<_>>();
   if keys.is_empty() {
      return BTreeSet::new();
   }
   let holes = vec!["?"; keys.len()].join(",");
   let query = format!("SELECT k FROM members WHERE k IN ({holes})");
   match sql(query, keys.into_iter().collect()).await {
      Ok(found) => {
         found
            .rows
            .iter()
            .filter_map(|row| {
               match row.first()? {
                  Column::Text(key) => key.rsplit(':').next()?.parse().ok(),
                  _ => None,
               }
            })
            .collect()
      },
      Err(err) => {
         write(Level::Warn, &format!("could not read members: {err}"));
         BTreeSet::new()
      },
   }
}

impl Server {
   fn copied_roles(&self, id: u64) -> Vec<&Role> {
      let mut roles = self
         .roles
         .iter()
         .filter(|role| !role.managed && role.id != id)
         .collect::<Vec<_>>();
      roles.sort_by_key(|role| (Reverse(role.position), role.id));
      roles
   }

   fn everyone(&self, id: u64) -> Option<&Role> {
      self.roles.iter().find(|role| role.id == id)
   }
}

impl Role {
   fn body(&self, id: Option<String>) -> RoleBody {
      RoleBody {
         id,
         name: self.name.clone(),
         color: self.color,
         hoist: self.hoist,
         mentionable: self.mentionable,
         permissions: self.permissions.clone(),
      }
   }
}

struct Destination {
   community:   bool,
   bitrate:     u32,
   permissions: bool,
   members:     BTreeSet<u64>,
   roles:       HashMap<u64, String>,
   channels:    HashMap<u64, String>,
}

impl Destination {
   fn channel(&self, channel: &Channel, id: Option<String>) -> ChannelBody {
      let kind = match channel.kind {
         ANNOUNCEMENT if !self.community => TEXT,
         STAGE if !self.community => VOICE,
         MEDIA if !self.community => FORUM,
         kind => kind,
      };
      let vocal = matches!(channel.kind, VOICE | STAGE);
      let forum = matches!(channel.kind, FORUM | MEDIA);
      ChannelBody {
         id,
         kind,
         name: channel.name.clone(),
         parent_id: channel
            .parent_id
            .and_then(|parent| self.channels.get(&parent).cloned()),
         permission_overwrites: channel
            .permission_overwrites
            .iter()
            .filter(|_| self.permissions)
            .filter_map(|overwrite| self.overwrite(overwrite))
            .collect(),
         nsfw: channel.nsfw,
         topic: channel.topic.clone().filter(|topic| !topic.is_empty()),
         rate_limit_per_user: channel.rate_limit_per_user.filter(|&seconds| seconds > 0),
         default_auto_archive_duration: channel.default_auto_archive_duration,
         default_thread_rate_limit_per_user: channel.default_thread_rate_limit_per_user,
         bitrate: channel
            .bitrate
            .filter(|_| vocal)
            .map(|bitrate| bitrate.min(self.bitrate)),
         user_limit: channel.user_limit.filter(|_| vocal).map(|limit| {
            if kind == VOICE {
               limit.min(MAX_VOICE_USERS)
            } else {
               limit
            }
         }),
         rtc_region: channel.rtc_region.clone().filter(|_| vocal),
         video_quality_mode: channel.video_quality_mode.filter(|_| vocal),
         available_tags: channel
            .available_tags
            .as_ref()
            .filter(|_| forum)
            .map(|tags| tags.iter().map(ForumTag::body).collect()),
         default_sort_order: channel.default_sort_order.filter(|_| forum),
         default_forum_layout: channel.default_forum_layout.filter(|_| forum),
      }
   }

   fn overwrite(&self, overwrite: &Overwrite) -> Option<OverwriteBody> {
      let id = if overwrite.kind == ROLE_OVERWRITE {
         self.roles.get(&overwrite.id)?.clone()
      } else {
         self.members.get(&overwrite.id)?.to_string()
      };
      Some(OverwriteBody {
         id,
         kind: overwrite.kind,
         allow: overwrite.allow.clone(),
         deny: overwrite.deny.clone(),
      })
   }
}

impl ForumTag {
   fn body(&self) -> ForumTagBody {
      ForumTagBody {
         name:       self.name.clone(),
         moderated:  self.moderated,
         emoji_name: self.emoji_name.clone().filter(|_| self.emoji_id.is_none()),
      }
   }
}

#[derive(Clone, Copy)]
struct Picks {
   name:        bool,
   icon:        bool,
   roles:       bool,
   channels:    bool,
   permissions: bool,
}

impl Picks {
   const fn field(&mut self, tag: Hook) -> Option<&mut bool> {
      match tag {
         Hook::Name => Some(&mut self.name),
         Hook::Icon => Some(&mut self.icon),
         Hook::Roles => Some(&mut self.roles),
         Hook::Channels => Some(&mut self.channels),
         Hook::Permissions => Some(&mut self.permissions),
         _ => None,
      }
   }

   const fn effective(mut self) -> Self {
      self.permissions = self.permissions && self.roles && self.channels;
      self
   }
}

struct Job {
   source:  u64,
   target:  Option<u64>,
   name:    String,
   picks:   Picks,
   stopped: Rc<Cell<bool>>,
}

impl Job {
   async fn server(&self, id: u64) -> Result<Server, Failure> {
      read(&format!("/guilds/{id}"), &self.stopped).await
   }

   async fn icon(&self, source: &Server) -> Result<Option<String>, Failure> {
      match &source.icon {
         Some(hash) if self.picks.icon => download_icon(self.source, hash).await.map(Some),
         _ => Ok(None),
      }
   }

   async fn channels(&self) -> Result<Vec<Channel>, Failure> {
      if !self.picks.channels {
         return Ok(Vec::new());
      }
      let path = format!("/guilds/{}/channels", self.source);
      let mut channels = read::<Vec<Channel>>(&path, &self.stopped).await?;
      channels.retain(|channel| {
         matches!(
            channel.kind,
            TEXT | VOICE | CATEGORY | ANNOUNCEMENT | STAGE | FORUM | MEDIA
         )
      });
      channels.sort_by_key(|channel| (channel.kind != CATEGORY, channel.position, channel.id));
      Ok(channels)
   }

   async fn copy_to_new(&self) -> Result<String, Failure> {
      let source = self.server(self.source).await?;
      let channels = self.channels().await?;
      let icon = self.icon(&source).await?;
      let roles = source
         .everyone(self.source)
         .into_iter()
         .chain(source.copied_roles(self.source).into_iter().rev())
         .collect::<Vec<_>>();
      let numbered = |ids: Vec<u64>, first: usize| {
         ids.into_iter()
            .zip(first..)
            .map(|(id, number)| (id, number.to_string()))
            .collect::<HashMap<_, _>>()
      };
      let to = Destination {
         community:   false,
         bitrate:     MAX_BITRATES[0],
         permissions: self.picks.permissions,
         members:     BTreeSet::new(),
         roles:       numbered(roles.iter().map(|role| role.id).collect(), 0),
         channels:    numbered(channels.iter().map(|channel| channel.id).collect(), 1),
      };
      let body = ServerBody {
         name: Some(self.name.clone()),
         icon,
         roles: self.picks.roles.then(|| {
            roles
               .iter()
               .map(|role| role.body(to.roles.get(&role.id).cloned()))
               .collect()
         }),
         channels: Some(
            channels
               .iter()
               .map(|channel| to.channel(channel, to.channels.get(&channel.id).cloned()))
               .collect(),
         ),
      };
      request(
         Some(WriteMethod::Post),
         "/guilds",
         Some(body.to_json()),
         &self.stopped,
      )
      .await?;
      Ok("Server copied.".to_owned())
   }

   async fn copy_to(&self, target: u64) -> Result<String, Failure> {
      let source = self.server(self.source).await?;
      let destination = self.server(target).await?;
      let channels = self.channels().await?;
      let icon = self.icon(&source).await?;
      let roles = if self.picks.roles {
         source.copied_roles(self.source)
      } else {
         Vec::new()
      };
      let everyone = source.everyone(self.source).filter(|_| self.picks.roles);
      let renames = self.picks.name || icon.is_some();
      let mut to = Destination {
         community:   destination
            .features
            .iter()
            .any(|feature| feature == "COMMUNITY"),
         bitrate:     MAX_BITRATES[destination.premium_tier.min(MAX_BITRATES.len() - 1)],
         permissions: self.picks.permissions,
         members:     if self.picks.permissions {
            known_members(target, &channels).await
         } else {
            BTreeSet::new()
         },
         roles:       iter::once((self.source, target.to_string())).collect(),
         channels:    HashMap::new(),
      };
      let mut steps = Steps {
         job:    self,
         done:   0,
         total:  usize::from(renames)
            + usize::from(everyone.is_some())
            + roles.len()
            + channels.len(),
         failed: 0,
      };

      if renames {
         let body = ServerBody {
            name: self.picks.name.then(|| self.name.clone()),
            icon,
            roles: None,
            channels: None,
         };
         steps
            .send(
               WriteMethod::Patch,
               &format!("/guilds/{target}"),
               body.to_json(),
            )
            .await?;
      }
      if let Some(everyone) = everyone {
         let body = EveryoneBody {
            permissions: everyone.permissions.clone(),
         };
         let path = format!("/guilds/{target}/roles/{target}");
         steps
            .send(WriteMethod::Patch, &path, body.to_json())
            .await?;
      }
      for role in roles {
         let path = format!("/guilds/{target}/roles");
         let made = steps
            .send(WriteMethod::Post, &path, role.body(None).to_json())
            .await?;
         if let Some(id) = made {
            to.roles.insert(role.id, id);
         }
      }
      for channel in &channels {
         let path = format!("/guilds/{target}/channels");
         let made = steps
            .send(
               WriteMethod::Post,
               &path,
               to.channel(channel, None).to_json(),
            )
            .await?;
         if let Some(id) = made {
            to.channels.insert(channel.id, id);
         }
      }
      Ok(match steps.failed {
         0 => "Server copied.".to_owned(),
         failed => format!("Finished, but {failed} could not be copied."),
      })
   }

   async fn run(self) {
      let result = match self.target {
         Some(target) => self.copy_to(target).await,
         None => self.copy_to_new().await,
      };
      let message = OPEN.with_borrow_mut(|open| {
         let shown = open
            .as_mut()
            .filter(|copier| copier.is_running(&self.stopped));
         match (result, shown) {
            (Err(failure @ (Failure::RateLimited | Failure::Refused(_))), Some(copier)) => {
               copier.running = None;
               copier.status = Some(failure.into());
               copier.refresh();
               None
            },
            (result, shown) => {
               if shown.is_some() {
                  open.take();
               }
               Some(result.unwrap_or_else(String::from))
            },
         }
      });
      if let Some(message) = message {
         toast(&message);
      }
   }
}

struct Steps<'job> {
   job:    &'job Job,
   done:   usize,
   total:  usize,
   failed: usize,
}

impl Steps<'_> {
   async fn send(
      &mut self,
      method: WriteMethod,
      path: &str,
      body: String,
   ) -> Result<Option<String>, Failure> {
      OPEN.with_borrow_mut(|open| {
         if let Some(copier) = open
            && copier.is_running(&self.job.stopped)
         {
            copier.status = Some(format!("Copying... {} of {}", self.done, self.total));
            copier.refresh();
         }
      });
      self.done += 1;
      match request(Some(method), path, Some(body), &self.job.stopped).await {
         Ok(reply) => Ok(reply.and_then(|reply| reply.get("id")?.text())),
         Err(Failure::Refused(reason)) => {
            write(Level::Warn, &format!("failed to copy one item: {reason}"));
            self.failed += 1;
            Ok(None)
         },
         Err(failure) => Err(failure),
      }
   }
}

fn node(tag: Hook, component: &Component) -> Result<Node, UiError> {
   Node::create(tag.into(), component)
}

const fn stack(gap: Space, align: Align) -> Stack {
   Stack {
      gap,
      align,
      wrap: false,
   }
}

fn text(value: &str, style: TextStyle) -> Component {
   Component::Text(Text {
      value: value.to_owned(),
      style,
      color: None,
   })
}

fn button(label: &str, style: ButtonStyle, disabled: bool) -> Component {
   Component::Button(Button {
      label: label.to_owned(),
      icon: None,
      style,
      active: false,
      disabled,
   })
}

fn toggle(label: &str, on: bool) -> Component {
   Component::Toggle(Toggle {
      label: label.to_owned(),
      on,
   })
}

enum Next {
   Stay,
   Close,
   Copy(Job),
}

struct Copier {
   source:   Listed,
   servers:  Vec<Listed>,
   target:   Option<u64>,
   picks:    Picks,
   new_name: String,
   status:   Option<String>,
   running:  Option<Rc<Cell<bool>>>,
   naming:   bool,
   select:   Node,
   options:  Node,
   toggles:  Vec<Node>,
   input:    Node,
   line:     Node,
   cancel:   Node,
   copy:     Node,
   _dialog:  Mounted,
}

impl Drop for Copier {
   fn drop(&mut self) {
      if let Some(stopped) = &self.running {
         stopped.set(true);
      }
   }
}

impl Copier {
   fn open(source: Listed, servers: Vec<Listed>) -> Result<Self, UiError> {
      let root = node(
         Hook::Dialog,
         &Component::Column(stack(Space::Md, Align::Stretch)),
      )?;
      root.insert(
         &node(
            Hook::Dialog,
            &text("Where should it go?", TextStyle::Heading),
         )?,
         None,
      );
      let select = Node::create_select(Hook::Target.into(), &targets(&servers, None))?;
      root.insert(&select, None);
      root.insert(
         &node(
            Hook::Dialog,
            &text("What should be copied?", TextStyle::Heading),
         )?,
         None,
      );
      let options = node(
         Hook::Dialog,
         &Component::Column(stack(Space::Md, Align::Stretch)),
      )?;
      let mut toggles = Vec::with_capacity(OPTIONS.len());
      for (tag, label, description) in OPTIONS {
         let row = node(
            Hook::Dialog,
            &Component::Column(stack(Space::None, Align::Stretch)),
         )?;
         let switch = node(tag, &toggle(label, true))?;
         row.insert(&switch, None);
         row.insert(
            &node(Hook::Dialog, &text(description, TextStyle::Muted))?,
            None,
         );
         options.insert(&row, None);
         toggles.push(switch);
      }
      root.insert(&options, None);
      let input = node(
         Hook::NewName,
         &Component::Input(Input {
            initial:     String::new(),
            placeholder: "New server name".to_owned(),
            style:       InputStyle::Plain,
            multiline:   false,
         }),
      )?;
      let line = node(Hook::Dialog, &text("", TextStyle::Muted))?;
      root.insert(&line, None);

      let footer = node(
         Hook::Dialog,
         &Component::Row(stack(Space::Sm, Align::Center)),
      )?;
      let cancel = node(
         Hook::Cancel,
         &button("Cancel", ButtonStyle::Secondary, false),
      )?;
      let copy = node(Hook::Copy, &button("Copy", ButtonStyle::Primary, false))?;
      footer.insert(&cancel, None);
      footer.insert(&copy, None);
      let dialog = open_dialog(
         &Dialog {
            title:    format!("Copy {}", source.name),
            subtitle: None,
            size:     DialogSize::Medium,
         },
         &root,
         Some(&footer),
      )?;
      let copier = Self {
         source,
         servers,
         target: None,
         picks: Picks {
            name:        true,
            icon:        true,
            roles:       true,
            channels:    true,
            permissions: true,
         },
         new_name: String::new(),
         status: None,
         running: None,
         naming: false,
         select,
         options,
         toggles,
         input,
         line,
         cancel,
         copy,
         _dialog: dialog,
      };
      copier.draw();
      Ok(copier)
   }

   fn is_running(&self, stopped: &Rc<Cell<bool>>) -> bool {
      self
         .running
         .as_ref()
         .is_some_and(|running| Rc::ptr_eq(running, stopped))
   }

   fn name(&self) -> &str {
      if self.picks.name {
         &self.source.name
      } else {
         self.new_name.trim()
      }
   }

   fn can_start(&self) -> bool {
      if self.running.is_some() {
         return false;
      }
      let picks = self.picks;
      match self.target {
         Some(_) => picks.name || picks.icon || picks.roles || picks.channels,
         None => (2..=100).contains(&self.name().chars().count()),
      }
   }

   fn hint(&self) -> String {
      let target = self
         .target
         .and_then(|id| self.servers.iter().find(|server| server.id == id));
      match target {
         Some(target) => {
            format!(
               "This adds to what is already in {} and deletes nothing. Copying roles also \
                changes its everyone permissions.",
               target.name
            )
         },
         None => "This creates a new server that you own.".to_owned(),
      }
   }

   fn refresh(&mut self) {
      let naming = self.target.is_none() && !self.picks.name;
      if naming != self.naming {
         if naming {
            self.options.insert(&self.input, None);
         } else {
            self.options.remove(&self.input);
         }
         self.naming = naming;
      }
      self.draw();
   }

   fn draw(&self) {
      let running = self.running.is_some();
      let mut picks = self.picks.effective();
      let _ = self
         .select
         .update_select(&targets(&self.servers, self.target));
      for (switch, (tag, label, _)) in self.toggles.iter().zip(OPTIONS) {
         let on = picks.field(tag).is_some_and(|on| *on);
         let _ = switch.update(&toggle(label, on));
      }
      let status = self.status.clone().unwrap_or_else(|| self.hint());
      let _ = self.line.update(&text(&status, TextStyle::Muted));
      let cancel = if running && self.target.is_some() {
         button("Stop", ButtonStyle::Danger, false)
      } else {
         button("Cancel", ButtonStyle::Secondary, running)
      };
      let _ = self.cancel.update(&cancel);
      let _ = self
         .copy
         .update(&button("Copy", ButtonStyle::Primary, !self.can_start()));
   }

   fn handle(&mut self, tag: Hook, event: Event) -> Next {
      if let Some(stopped) = &self.running {
         match (tag, event) {
            (Hook::Dialog, Event::Dismissed) => return Next::Close,
            (Hook::Cancel, Event::Press) if self.target.is_some() => {
               stopped.set(true);
               self.status = Some("Stopping...".to_owned());
            },
            _ => {},
         }
         self.refresh();
         return Next::Stay;
      }
      match (tag, event) {
         (Hook::Dialog, Event::Dismissed) | (Hook::Cancel, Event::Press) => return Next::Close,
         (Hook::Target, Event::Input(value)) => {
            self.target = value.parse().ok();
            self.picks.name = self.target.is_none();
            self.picks.icon = self.target.is_none();
         },
         (Hook::NewName, Event::Input(name) | Event::Submit(name)) => self.new_name = name,
         (Hook::Copy, Event::Press) if self.can_start() => {
            let stopped = Rc::new(Cell::new(false));
            self.running = Some(Rc::clone(&stopped));
            self.status = Some("Copying...".to_owned());
            self.refresh();
            return Next::Copy(Job {
               source: self.source.id,
               target: self.target,
               name: self.name().to_owned(),
               picks: self.picks.effective(),
               stopped,
            });
         },
         (tag, Event::Toggled(on)) => {
            let available = tag != Hook::Permissions || (self.picks.roles && self.picks.channels);
            if available && let Some(pick) = self.picks.field(tag) {
               *pick = on;
            }
         },
         _ => return Next::Stay,
      }
      self.status = None;
      self.refresh();
      Next::Stay
   }
}

fn targets(servers: &[Listed], target: Option<u64>) -> Select {
   Select {
      entries:  iter::once(SelectEntry {
         value: NEW_SERVER.to_owned(),
         label: "New Server".to_owned(),
      })
      .chain(servers.iter().map(|server| {
         SelectEntry {
            value: server.id.to_string(),
            label: server.name.clone(),
         }
      }))
      .collect(),
      selected: Some(target.map_or_else(|| NEW_SERVER.to_owned(), |id| id.to_string())),
   }
}

async fn open(id: u64) -> Result<Copier, String> {
   let mut servers = read::<Vec<Listed>>("/users/@me/guilds?limit=200", &Cell::new(false)).await?;
   let source = servers
      .iter()
      .position(|server| server.id == id)
      .map(|at| servers.swap_remove(at))
      .ok_or("This server is not in your server list.")?;
   servers.retain(|server| server.permissions & ADMINISTRATOR != 0);
   servers.sort_by_key(|server| server.name.to_lowercase());
   Ok(Copier::open(source, servers)?)
}

thread_local! {
   static ACTION: RefCell<Option<Action>> = const { RefCell::new(None) };
   static OPEN: RefCell<Option<Copier>> = const { RefCell::new(None) };
}

struct ServerCloner;

#[sunbird_sdk::plugin(
   platform: "desktop",
   grants: [gateway, discord_write, http],
   description: "Right-click a server to copy its name, icon, roles, channels and permissions to a new server or one you manage",
   version: "1.0.0",
   author: "LNTR612",
   tags: Hook,
)]
impl Plugin for ServerCloner {
   async fn init() -> Result<(), String> {
      let action = add_menu_action(Hook::Menu.into(), MenuTarget::Guild, &MenuAction {
         row:         Choice {
            label:  "Copy Server".to_owned(),
            icon:   None,
            danger: false,
         },
         priority:    0,
         conditional: false,
         children:    Vec::new(),
      })?;
      if let Err(err) = action.place(MenuSide::With, MenuRow::Privacy.name()) {
         write(Level::Info, &format!("menu row stays last: {}", err.name()));
      }
      ACTION.set(Some(action));
      Ok(())
   }

   async fn menu_action(_tag: Hook, _child: Option<u32>, _target: MenuTarget, id: u64) {
      match open(id).await {
         Ok(copier) => OPEN.set(Some(copier)),
         Err(reason) => toast(&format!("Could not open Copy Server. {reason}")),
      }
   }

   async fn ui_event(tag: Hook, event: Event, _place: Place) {
      let next = OPEN.with_borrow_mut(|open| {
         open
            .as_mut()
            .map_or(Next::Stay, |copier| copier.handle(tag, event))
      });
      match next {
         Next::Stay => {},
         Next::Close => {
            OPEN.take();
         },
         Next::Copy(job) => job.run().await,
      }
   }
}
