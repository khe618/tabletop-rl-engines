# Five Tribes: contents, sources and rulings

What `rust/five_tribes_core` is built from. Base game with Fakirs (the first printing had Slaves with the same
use), two to four players, no expansions.

Sources: **R** the published [rulebook](https://cdn.1j1ju.com/medias/f7/f4/86-five-tribes-rulebook.pdf) (Days of Wonder); **H** the
published help sheet that explains every Djinn (April 2016); **D** Bruno Cathala's answers on
[Tric Trac](https://forum.trictrac.net/t/five-tribes-questions-de-djinns/139066); **B** a ruling on BoardGameGeek (2014-08-20), known only
from a summary. **A** Board Game Arena's version of the game. **Our reading** means that no published answer was found.

## In the box

| What | Numbers | Checked with |
|---|---|---|
| Tiles | 6 Oases (8 points), 5 Villages (5), 8 Small Markets (6), 4 Large Markets (4), 7 Sacred Places (6, 6, 6, 6, 10, 12, 15) | two open-source versions (otac0n/GameTheory, guoruihan/BoardGameBench) and ludorium.at |
| Meeples | 16 Viziers, 20 Elders, 18 Merchants, 18 Builders, 18 Assassins | R |
| Resource cards | 2 each of Ivory, Jewels, Gold; 4 each of Papyrus, Silk, Spice; 6 each of Fish, Wheat, Pottery; 18 Fakirs | R, misutmeeple.com, ludorium.at |
| Suits | 1, 3, 7, 13, 21, 30, 40, 50, 60 | R |
| Turn Order track | 0, 0, 0, 1, 3, 5, 8, 12, 18 | R, the same two versions |
| Palm Trees, Palaces | 12 and 10 (3 and 5 points) | R |
| Djinns | 22; names, points and costs in `src/data.rs` | H, two open-source versions |

## Rulings

| Case | Ruling | Source |
|---|---|---|
| Several markers on 0 | Whoever bid 0 last plays first among them. | R |
| No spot for 0 left, and not enough gold | Sell Merchandise to pay. | B |
| Neither gold nor Merchandise left either | The next free spot, for what they have. | Our reading |
| Where a move may end | On a tile that had a meeple of the last one's color before the move. | R |
| Going back | Never straight back to the tile one just came from; a loop is fine. | R |
| Assassins' reach | Counted sideways, never diagonally; the last tile itself is in reach. | R |
| Must Assassins kill? | Yes, if somebody is in reach. | R |
| A kill that would need Fakirs | Never forced. | Our reading |
| Control | An emptied tile without a camel is taken at once, and the last tile before one emptied by Assassins. | R |
| Killed and used meeples | Go back into the bag, except Viziers and Elders that were taken. | R |
| Powers with a cost | Once each a turn, in one's own turn, also right after getting the Djinn. | R |
| Selling | After the tribe and the tile have acted. | R |
| Nobody can move | The round is played to its end; powers still work. | R |
| Ties | The victory is shared. | R |
| Leta, Anun-Nak | The tile has no camel, meeple, Palm Tree or Palace. | H |
| Utug | The tile has meeples and nothing else. | H |
| Anun-Nak | The tile is chosen before the meeples are drawn. | D |
| Anun-Nak with fewer than 3 meeples in the bag | Can't be used. | A |
| Hagis, Lamia | Any of the eight tiles around. | D |
| Marid | Pays for every meeple dropped. | D |
| Nekir | Pays once for the Assassins' work, however many they kill. | D |
| Ba'al | Pays for every Djinn, so 4 gold if an opponent takes two. | D |
| Ba'al himself | Pays nothing for his own arrival. | Our reading |
| Echidna | Doubles the part that Fakirs bring, too. | D |
| Kandicha, Merchant killed | The top card of the pile. | H |
| Kandicha, Builder killed | The gold it would have brought: 1 for each blue tile among the nine around where it stood. | H; the place is our reading |
| Kumarbi | Can be used for each of one's bids. | Our reading |

## On the site

- Gold lies face down, so the site shows only your own until the end. All payments are public, so it can be counted. The bots are given the sums.
- Cards that somebody draws from the pile (Sloar, Kandicha), and the three Djinns that Sibittis draws, are shown to that player only. The bots don't know them either.

## Compared with Board Game Arena (2026-12-30)

- Its help page, the texts of all 22 Djinns and the powers' costs agree with ours. New to us was only that Anun-Nak needs 3 meeples in the bag.
- The two whole rounds (8 turns) recorded in its tutorial replay in our engine without a difference: turn order, gold, cards, camels, Palm Trees, Palaces, kills and sales.
- Not checked in play: no Djinn's power is used in that recording (two are summoned, Shamhat and Haurvatat, which only count at the end), so all 22 are
  compared by their texts only. The end of a game and its scoring aren't in it either, nor games with three or four players. A search for an unrated game against people found no opponent.
- There, a player with neither gold nor goods for any free spot has to concede; here they get the next spot for what they have. With at most three other markers on the free spots for 0 this can only come up for the fourth marker.
