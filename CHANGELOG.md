# Changelog

## 1.3.0

### New

- **Camera backgrounds:** blur what is behind you, or pick one of Discord's backgrounds or your own picture (your own
  needs Nitro). This uses a file that comes with Discord's official app, so it only works on PCs that have it. If the
  file can't be read, the whole picture is blurred.
- Shop banners, bundles and Nitro credits move. Nameplates and profile effects play when you point at them, and
  nameplates also do so in direct messages, the member list and your own panel.
- "Record Voice Message" in the + menu records without holding a button.
- Settings: overlay options are grouped and can be set per game, and the server list in Activity Privacy can be
  searched and sorted.
- Quests link to their terms, and the Nitro page shows the starting price.

### Changed

- The "+" after a message's reactions is always shown.
- A new thread opens beside its channel.
- The menu of a direct message follows Discord's order, and Mark As Read is greyed out when there is nothing to read.
- The notice about blocked accounts is gone from the Friends page: they are listed in the settings.

### Fixed

- Dark text on white buttons is no longer too bold.
- Your profile effect plays on the card above the account menu, and starts over each time you open the profile
  editor.

## 1.2.1

### Changed

- **High Performance Mode:** GIFs keep playing, and Velora draws at most 60 frames a second. In a test channel with
  50 messages a second, it uses 3% of a processor core instead of 57%.
- Shop and Quests pictures are decoded at the size they are shown, which takes less memory.
- PCs with 8 GB of memory or less, or up to 4 processor threads, keep fewer pictures in memory.
- Bundles in the shop zoom in when you point at them.

### Fixed

- With Liquid Glass, the idle status is a moon again instead of a plain yellow disc. Do Not Disturb, offline and
  mobile have their cut-outs back too.
- Pointing at a card in the shop no longer pushes the cards next to it to the right.
- Discover fits narrow windows: the tabs no longer run under the search box, and the banner grows with its text.
- The shadow behind a server's name fades out over its banner instead of stopping at a hard line.
- When Discord refuses a click on an app's button, its reason is shown next to "This interaction failed".
- The picture, banner, avatar decoration and nameplate someone set for one server are shown there instead of their
  usual ones.
- A profile effect plays its opening animation every time the profile is opened.
- Role icons are shown in the member list, and a server's rules channel has its own icon.

## 1.2.0

### New

- **Shop:** rebuilt around Featured, Browse (with search, sorting and filters), the Orbs Shop and the game shops.
  Cards grow a little under the pointer and preview the item on your own profile.
- **Product pages:** click a card to try the item on, see what a bundle contains and pick a colour. Buying stays
  on discord.com.
- **Account settings:** your age group is shown next to your account standing.

### Changed

- The Friends page takes 1.7 ms to prepare a frame instead of 7.3 with 3,000 friends.
- The music player hides when nothing is playing, and comes back by itself when a song starts.
- The profile panel in a direct message no longer turns grey with Liquid Glass.

### Fixed

- A window opened while the screen was off could stay empty: Velora now opens a new one when the screen is back.
- Headings, lists, small text and code keep their form inside a quote, and `>>>` quotes the rest of the message.
- Slash commands mentioned in a message or a channel topic show their name instead of their raw code.
- Channel names with a vertical bar are spaced like Discord's.
- The message box of a group no longer puts an @ before the group's name.

## 1.1.0

### New

- **Reporting:** report a server, a message or a profile to Discord from inside Velora. Nothing is sent
  until you press the last button.
- **Shop:** choose a product's colour, add it to your wishlist, and copy or open its link.
- **Family Center:** Settings → Account lists the accounts linked to yours. Linking stays on discord.com.

### Changed

- Pictures in channels load much faster: they are fetched as WebP, about 38 KB instead of 280 KB for a
  typical announcement picture, and the ones on screen no longer wait behind the ones above.
- Going back to a channel within 15 minutes shows its small pictures without downloading them again.

### Fixed

- Going back to a channel you had left on a message that is now hidden shows the newest messages.
- Bundles in the shop list what they contain.

## 1.0.0

The first release, based on RustCord 0.4.58. What is different from it:

### New

- **Liquid Glass**, a UI theme with see-through rounded panels, floating bars and a blurred backdrop,
  beside Classic, macOS and Horizontal.
- **A redesigned voice page:** participant tiles, stream tiles and controls that keep their shape in small windows.
- **Server welcome pages**, and redesigned event and invite cards.
- **A music player** at the bottom of the sidebar for Spotify, Deezer and Apple Music, with cover art.
- **Activities in calls:** see what is running, start one, join a friend's.
- **Your own profile is an editor:** board, activity and wishlist, with a live preview.
- **Console games** show the game's own icon, and games with tiny icons show their cover.
- **French, complete**, with the shop, quests, dates and prices written the French way.
- **A visual identity of its own:** logo, violet accent, 124 interface icons and every built-in picture.

### Changed

- The preview of your own stream runs at up to 60 fps, instead of dropping frames that arrived early.
- Joining a server you are only visiting opens its page on discord.com, in your browser.
- Double-clicking the shortcut twice no longer opens two windows.
- Menus, headers, lists and dialogs were re-spaced, and long names end in "…" instead of being cut.
- New versions are only announced (if you ask for it), never installed on their own: Velora's releases
  aren't signed with an update key yet.

### Fixed

- The window going black or freezing after leaving full screen or changing the theme while sharing.
- Blurry icons, activity pictures and small call tiles.
- Changing your status from the account menu.
- Deleting a server with two-factor authentication on.
- Dialogs that opened and closed on a quick click, and Enter doing nothing after picking a file.

### Removed

- The FakeNitro, FakeMessage, MessageLogger and ShowHiddenChannels plugins.
- Discord's logo, icons, artwork and fonts, which RustCord included or downloaded.
- RustCord's website, server, badge registry, package-manager files and donation links.
