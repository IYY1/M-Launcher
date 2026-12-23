# Privacy

M Launcher has no account, no ads, no analytics and no tracking. Your library, play time, notes and settings stay in `%APPDATA%\M-Launcher` on your PC. API keys you add are kept in Windows Credential Manager.

## What goes online

The program goes online to show prices, covers, news, trophies and game lengths. It asks these services directly, and like any website they can see your IP address.

| Service | What it is asked | When |
|---|---|---|
| Steam | Game IDs and names. The Steam IDs of the accounts on this PC, to read their public wishlists; you can choose which accounts. Your Steam API key, if you add one | Covers, prices, news, trophies, wishlist |
| Epic Games | Nothing about you for the free games list. Your own sign-in if you connect Epic trophies | Free games, trophies |
| M Launcher's own game-length service (Cloudflare) | Steam game IDs and game names | Finding how long your games take |
| HowLongToBeat | Game names | Finding how long your games take |
| IGDB (Twitch) | Game names, with your own key if you add one | Game lengths and covers |
| SteamSpy | Steam game IDs and tags | Finding similar games, multiplayer games |
| CheapShark | Steam game IDs | Comparing store prices |
| open.er-api.com | Nothing about you | Exchange rates |
| PCGamingWiki, Microsoft Store catalog | Game names or IDs | Covers and settings information |
| GitHub | Nothing about you | Checking for updates, and downloading Legendary if you connect Epic trophies |

## The game-length service

This is the only server that belongs to the project. It receives Steam game IDs and game names, looks them up on IGDB and sends back the lengths. It isn't sent your name, your Steam ID or anything else about you. Answers are cached for a week. The code is in [`server/lengths`](server/lengths).

## MESH Ranks

The optional companion is off by default in the installer. What it does online is described on [its own page](https://github.com/IYY1/MESH-Ranks#is-it-safe).

## Deleting your data

Uninstall M Launcher from *Installed apps* and tick the option to delete its data. That also removes the keys saved in Windows Credential Manager.

Questions: [open an issue](https://github.com/IYY1/M-Launcher/issues).
