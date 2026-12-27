# Changelog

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
