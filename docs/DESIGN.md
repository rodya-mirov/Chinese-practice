# Chinese Practice: design

Status: draft for review, 2026-12-24

## What this is

A desktop app that writes you a short Chinese story each day out of words you already know, then talks with you about it. It adds what flashcards lack: words in context, and a different context each time. An iPhone/iPad app follows later.

**The basic loop:** you choose what kind of story you want, press "Write story", read a 100–150 word story, and talk about it with the app. For now that conversation is mostly in English.

We build that loop with canned text first, then connect a real model, then make it use your vocabulary. The [milestones](#milestones) give the order. This document describes where those milestones lead, so much of it isn't built in the first one.

**Not planned yet:** speech, iOS, syncing between devices, accounts.

**Decided so far:** simplified characters, and Anki stays. Anki does most of the memorization, and this app does context, with flashcards for the words met in its stories. More may move into this app over time, and it could eventually replace Anki.

## The main idea

Three jobs are easy to blur together, so the design keeps them apart:

1. **Rust chooses the words.** It picks which of your words to practise, starting with those that are up for review.
2. **The model writes.** It gets a level, a premise and those few words, and returns a story.
3. **Rust looks at the result.** It splits the text into words and compares them with the database.

The third job exists because models don't reliably do what they are asked. It shows whether the chosen words are really there, and which others the story used. It doesn't make the model start again: meeting unfamiliar words is part of the point.

## How a story gets made

This is the target for milestone 4. How words are chosen and practised is under [Practising words](#practising-words).

1. **Pick review words.** Choose a few words from the database, starting with those that are [up for review](#practising-words).
2. **Pick a premise.** Rust draws one of each at random from the chosen pack of [story ideas](#story-ideas), and passes one-line summaries of recent stories to avoid. Left alone, models tend to write the same story about 小明 going to the park.
3. **Generate.** The prompt stays simple: write at roughly this [level](#difficulty), with some extra conversational glue where it helps, and use each of these words at least twice. The model is not given the whole vocabulary or told to keep to it, because complicated prompts have caused trouble.
4. **Look at the result.** Split the story into words, and note which chosen words it used and which other words it has. Every word that is up for review or was looked up can be practised afterwards, not only the chosen ones.

An unfamiliar word is not an error, and a story is never rewritten or refused because of one. This matters most for 东北话, whose words are mostly not in the database.

**Prior work.** [SRS-Stories](https://arxiv.org/abs/2512.18362) (EMNLP 2025) tested this idea in English, Polish and Chinese. For Chinese, simple prompting did better than elaborate planning. Its rewrite strategies met most of the new-word targets (about 79%, against 19% for plain prompting) but let in more unknown words (6–7%, against 1.7%). That is one more reason to ask for a level and a few words instead of enforcing a list. Their stories were much longer than ours, and their models are now old.

## Practising words

Decided on 2026-12-27, for milestone 4. It works like Anki, except that the words come from stories.

**A word is up for review if it is new or due.** New means never reviewed, and every imported or added word starts that way. The two are counted separately. Ignored words are never up for review.

**Each word is in one of Anki's states**, worked out from the review log and never stored: new, learning (only graded "again" so far), review, or relearning (forgotten after it was learned). Leeches are left out, and so are [short steps](#when-a-word-is-due), but [the drill](#the-drill) repeats a word until it is remembered.

**A story asks for 5 review words**, or any number from 0 to 10. Words last graded "again" come first, then other due words, starting with those closest to being forgotten, and then new ones in the order they were added. The model may leave some out, and that is fine.

**If too few words are up for review, the rest are picked at random** from the other words that aren't ignored. Decided on 2027-01-01. Picking the words that are due soonest would ask for the same few in story after story until they were due. Random ones also give the model something different to start from each time. They follow the usual rules for cards, so they don't get one just for having been picked, and their schedule doesn't change.

**After the story comes practice, in two stages.** Decided on 2026-12-28. A button at the bottom of the chat collects the words of the story and of every message so far. First come the new words, to add or skip, and then a drill on flashcards, which includes the ones just added. It is like a deck made for the occasion: only words of this chat, not everything that is due.

| Word | What happens |
|---|---|
| In the database, not up for review and not looked up | Nothing. It comes up in a later story, once it is due |
| In the database, up for review or looked up in this chat | A card shows the word, then its pinyin and meaning, and the user grades it again, hard, good or easy |
| Not in the database | Before the cards, it can be added as a new word, which gets a card, or skipped. A skipped word is offered again after the next story that has it |

- **Only a graded card changes a word's schedule.** Seeing, using or looking up a word doesn't.
- **A word that was looked up gets a card, even if it isn't due.** Decided on 2026-12-28, after looking words up had made no difference at first. It often means that the word was forgotten, but it can also be curiosity. So the card says how often it was looked up, once the answer is shown and above the pinyin where it is noticed, and the user still chooses the grade. Ignored words get no card, and words outside the vocabulary only get one if they are added.
- **What counts is a lookup in the same chat**: a word that was clicked in study mode, in the story or any message. The characters listed below a longer word don't count, and neither do other chats or the vocabulary page. The counts come from the [log of lookups](#data).
- **A review word gets a card even if it is only inside a longer word**, such as 雪 in 下雪. Otherwise it could be asked for in story after story without ever being practised. The same goes for a word that was looked up, because the text may have been split differently then. The longer word is still a word of its own. Other words only count on their own.
- **A missed word comes back until it is remembered**, as in Anki. At first each word was shown only once, but that is a poor way to learn it. [The drill](#the-drill) has the rules.
- **Grades may run high**, because the word was just read in context. That is accepted.
- **New words wait while enough others are due**, because a story asks for those first. That is intended, decided on 2026-12-29: words already begun should be learned before new ones are taken on. Stories also bring in many more words than they are asked for. It can be looked at again if they become too easy or have too little to learn.
- **Rare words may pile up**, because they mostly appear only when they are chosen. Whether that needs an answer will show once the app has been used for a while.

### The flashcards

"Mark practice", below the box for typing, replaces the chat with its flashcards until they are finished or the user goes back to the story.

- **New words come before the cards**, in one list with their pinyin and meaning. "Add" saves a word at once, as a new one. "Start drill" skips the rest and settles the cards. Until then nothing has started: after leaving, the list is there again, without the words already added. If there are no new words, practice begins with the cards.
- **Due words come first, then those that were only looked up, then new ones.** Otherwise they are in the order of the chat. That way, stopping early skips the least.
- **An answer is saved as soon as it is given.** Stopping partway keeps the answers so far.
- **Practice can be interrupted**, by looking at another page, going back to the story or quitting the app. The button then says "Continue practice", and goes on with the words that aren't finished. The words are settled when the drill starts, so later messages and lookups add no cards, and new words aren't offered again. If there are no cards, it hasn't started and can be tried again later. To know this, the chat keeps when it started and which words got a card.
- **A chat is practised once.** "Finish", after the last card, closes it: the button is disabled and the chat has a check mark in the sidebar, so that the ones still to do stand out. The conversation can go on, but its words are no longer collected.
- **Meanings look as they do in [study mode](#study-mode)**: every reading with its pinyin, and its meanings one by one. They come from the dictionary, and from the vocabulary only for words that the dictionary doesn't have. The list of new words and the [vocabulary page](#the-vocabulary-page) do the same.
- **The keyboard is enough.** Return shows the answer and then means "good", 1 to 4 are the four grades, and Cmd+Z undoes the last one. Holding a key down doesn't run through the cards.
- **An added word has all its readings**, as the words from Anki do: 长 is one word, "cháng / zhǎng". Surnames and mere variants are left out if the word means anything else. Places, peoples and dynasties are kept: 东北 is also "Northeast China". Words that the dictionary doesn't have aren't offered.
- **It needs the language data**, for splitting the text, and waits for the download if it isn't there yet.

`Study` in `core` finds the words, and `Vocabulary` records the grades, with the time taken up to a minute.

### The drill

- **The steps are like Anki's**, but without its minutes of waiting:

    | Word | Finished by |
    |---|---|
    | Never graded "good" or "easy" before the drill | "Good" twice, or "easy" once. "Again" starts over |
    | Missed, now or in an earlier practice that didn't get it back | "Good" or "easy" once |
    | Any other | Anything but "again" |

- **"Hard" keeps a new or missed word in the drill**, as often as it is chosen, and doesn't undo a "good". It means "right, but not sure yet". Each one also tells FSRS that the word is difficult, so over time it comes back more often.
- **After a miss, FSRS alone decides when a word is due.** A strong word comes back in days instead of months, and a weak one the next day. An extra rule for that was considered and left out.
- **A word that isn't finished goes to the back of the queue**, so that it doesn't come back at once unless it is the last one.
- **The progress is the words finished, out of all the words**, and how many need one more "good", because the first round of new words otherwise seems to do nothing. Repeating a card doesn't change the total.
- **Each button says what it would do**, as in Anki: "this session" if the word would come back in the drill, or else in how many days it would be due, such as "8d". Unlike in Anki, that isn't when it will be seen, because it waits for a story that has it. The button's tooltip says so. `core` works the outcomes out with the rules that a grade then follows.
- **A grade can be undone**, for when the wrong one was clicked. "Undo" goes back to that card with its answer, to choose again. It can go back several cards, also after the last one, until practice is left or finished.
- **An undone review stays in the log**, which is never changed, but is named in `undone_reviews`, and nothing counts it.
- **The queue isn't saved anywhere.** `Drill` in `core` works it out from the chat's cards and the log: first the cards not graded since the drill started, then the unfinished ones, by when they were last graded. So it survives an interruption, and undoing a review puts its card back where it was.

### When a word is due

`Scheduler` in `core` replays a word's graded reviews and says what state it is in, how well it is remembered and when it is due. Nothing of this is stored, so a changed setting applies to the whole history at once.

- **The `fsrs` crate models the memory**: stability, difficulty and the chance of recall. The states and days are our own code.
- **There are no short steps.** In Anki, a new word comes back after 1 minute with "again" and 10 with "good", and only then waits for days. Here [the drill](#the-drill) repeats a word without any waiting, whatever the schedule says. "Again" leaves it up for review, and every other grade is good until at least the next day. Later reviews on the same day count for less, as FSRS has it.
- **A word is due when the chance of recall has fallen to 90%**, but at least once in 180 days. It becomes due at 4 in the morning, when a new day starts.
- **It uses FSRS-6, though the crate has FSRS-7 too.** After a first "easy", FSRS-6 waits 8 days and FSRS-7 about 54. That is long for a word that was just read in a story. The parameters in the settings decide the version, and none means FSRS-6 with its defaults.
- **Unlike in Anki, the days aren't varied at random**, so words learned together can come back together.

The settings are in the vocabulary database, and there is no screen for changing them yet. One that makes no sense has its default.

### Constructions

Decided on 2027-01-01. Some grammar belongs to particular words but isn't one word, such as 就是…也… or 一边…一边…. Stories seldom use these unasked, so they are practised directly, much as words are. They are kept apart from the words, because the [splitter](#splitting-text-into-words) takes the words of the vocabulary as pieces of text.

- **The list is our own**, because CC-CEDICT has no entries for them. It is in `constructions.json` in `core`. Each has a pattern with its pinyin, a meaning, a short note and an example. A fluent speaker should check it.
- **They are data in the vocabulary**, in a table like that of the words, and everything reads them from there. The app fills the table from its list, and keeps those rows like the list when it changes: new ones are added, the wording follows, and dropped ones go, though their reviews stay. One that comes back later is practised again, even if it was ignored before. Rows that didn't come from the list are never touched, so there can be others, but there is no screen for adding them yet.
- **All of them are practised**, as all words are. At first each had to be chosen, but on 2027-01-01 that turned out to be only in the way. One can still be [ignored](#the-vocabulary-page), as a word can.
- **Each has an ID that never changes**, because the reviews are saved under it.
- **A story asks for one construction**, beside its review words, unless all are ignored. It is picked as [words are](#practising-words): up for review first, and otherwise at random.
- **The model quotes the sentence where it used the construction**, and Rust checks that the quote is in the story. Looking for the pattern alone isn't reliable: in a trial on saved stories, most matches for 一…就 were something else. Without the quote, or if it isn't in the story, the story is kept but the construction counts as not found.
- **"How this was made" shows the construction** and the sentence with it, and the chat keeps both.
- **It works well.** On 2027-01-01, Sonnet 5.6 wrote 10 stories in standard Mandarin and 6 in 东北话, and Haiku 5.5 wrote 24, each with another construction. All of them used it, mostly once and where it fit. The quote was exact in 39 of the 40, and no story came back without its text. To try it again, run `cargo run -p chinese-practice-core --example constructions`.
- **After the story, it gets a flashcard** if it is up for review and the quote was found. Its card comes before those of the words. Otherwise there is none that time, and a later story can ask for it again. The card is a plain one: the pattern on the front, and the pinyin, meaning, note and example on the back. The reading is the real practice, and the card is mostly a check that it was remembered. Filling in a gap in the story's sentence was considered and left out.
- **The [drill](#the-drill) and the [schedule](#when-a-word-is-due) are the same as for words**, but the reviews are in a table of their own. An ignored construction has no card, and keeps its reviews.

**Study mode doesn't know constructions.** Clicking 一边 in a story explains that word, and not 一边…一边…. That may come later.

**Writing a sentence of your own**, which the model corrects, may come later. It depends on how [corrections](#open-questions) will work.

## Data

SQLite, except for the [history](#history) of chats. The [spending record](#spending-record) comes first, in milestone 2, and vocabulary follows in milestone 3. Migrations run when a database is opened, all of them in one transaction, so one that fails changes nothing. The database is [backed up](#backups) first.

**Vocabulary databases are swappable.** A database is one self-contained file, and the app opens whichever path it is given. The default is in the app's data directory. No vocabulary lives anywhere else, so switching files switches everything about your words. Stories and conversations are kept apart from it, so switching doesn't hide them.

The default is `vocabulary.sqlite`, and `CHINESE_PRACTICE_VOCABULARY` names a different file to use. With the mock backend or `CHINESE_PRACTICE_CONTEXT=test`, it is `vocabulary-test.sqlite` instead, so tests can't touch the real words.

**Databases never go in git.** The GitHub repo is public. `.gitignore` covers database files, Anki exports, and a `data/` folder for local copies.

| Table | Holds |
|---|---|
| `words` | One row per written word: simplified form (the key), traditional form, pinyin, meaning, and whether the user has chosen to ignore it |
| `reviews` | Append-only log of graded reviews: word, exact time, grade (again, hard, good, easy), kind (learning, review, relearning, manual), interval before and after, ease and time taken |
| `undone_reviews` | Append-only log: the reviews that were [undone](#the-drill) and when, of words and constructions. They count for nothing |
| `word_events` | Append-only log: word, time, message, and kind (`seen`, `used`, `looked_up`) |
| `construction_reviews` | The same as `reviews`, for [constructions](#constructions), by their IDs |
| `constructions` | One row per [construction](#constructions): its ID, pattern, pinyin, meaning, note, example with translation, whether it came from the app's list, and whether the user has chosen to ignore it |
| `construction_choices` | Not used any more: which constructions were chosen for practice, when that had to be done |
| `settings` | What the [scheduler](#when-a-word-is-due) needs: the recall rate to aim for, the hour a new day starts, the maximum interval and FSRS's parameters |

**Where a word came from isn't recorded.** Which deck or HSK level it was in makes no difference to practising it.

**Strength is calculated, not stored.** It comes from the logs, so a better rule can be applied to the full history later. "Recently used" is a query over the log too, not a separate counter that could drift.

**The review log is enough to imitate Anki.** Anki has two schedulers. The older one, SM-2, keeps an interval and an ease for each card. The newer one, [FSRS](https://github.com/open-spaced-repetition/awesome-fsrs/wiki/The-Algorithm), estimates how long a memory lasts (its *stability*, the days until the chance of recall falls to 90%) and how difficult the card is, and gets the chance of recall today from those. FSRS can be replayed from each review's time, grade and kind. The `fsrs` crate does that, and Anki uses it too. Anki's own code is AGPL, so none of it is copied.

**No word is ever finished.** There is no `known` status that takes a word out of practice, because even a well-known word is forgotten if it is never used. A strong word only comes up less often, and still every six months or so. What matters is when a word is due next.

**Looking a word up is logged** with the story or message it was in, so that the [flashcards](#practising-words) can include it. Words seen aren't logged, because nothing uses them, and they can be filled in from the [history](#history) later. Neither one changes a word's strength.

**Seeing a word is not evidence that you know it.** The log has separate kinds for `seen`, `used` and `looked_up` for that reason, though only `looked_up` is written so far. If exposure alone kept a word fresh, the app would report healthy vocabulary while you skimmed past words you had forgotten.

**Known limitation:** one row per written form means 长 (cháng / zhǎng) counts as one word. This is accepted for now, because telling them apart needs context the word splitter doesn't have.

IDs for events, chats and messages are UUIDs, so two devices' logs can later be merged by taking the union. An event names its message by that ID.

### Changing what is saved

Decided on 2026-12-28, after a renamed field made a finished chat look unpractised.

- **Saved fields and stored names are never renamed**, and never get another meaning or shape. Something new gets a new field, and the old one is converted when it is read.
- **A format is fixed once any build has saved real data with it**, even one that was never merged. After that, a change needs a new format number or a new migration.
- **There is a sample of every format**, in `crates/core/saved`. The tests read each one, and check that the app writes exactly the newest. The migrations are there too.
- **Samples and migrations are only ever added.** CI checks every commit of a pull request for that, because a sample could otherwise be changed along with the code.
- **Fields that the app doesn't know are kept** when a chat or the story options are saved again, and the log names those of a chat. A mistake can then hide something, but not destroy it.

### Filling the database

**The first words came from the user's Anki decks, in a one-time import.** It was done by hand, by the user and a coding agent, with a throwaway script. The app can't import decks. It can add the [HSK's word lists](#word-lists). The decks name their fields differently and need cleaning up: HTML, definitions that hold several fields in one, the same word in two decks, and the odd typo.

**Only the words are imported, not the Anki history.** The review log starts empty, and reviews done in Anki stay there. Every imported word starts as new, even one already studied in Anki. Practice will sort that out.

- **Words missing from CC-CEDICT** are added by hand, with their pinyin and meaning. The splitter gets the database's words too, so that it finds them in a story.
- **HSK 2** came next, in the same way. The decks have every word of levels 1 and 3 of the 2012 revision of old HSK, so level 2 is from that revision too. Other lists of old HSK 2 differ by a few words.
    - The word list is from [glxxyz/hskhsk.com](https://github.com/glxxyz/hskhsk.com). The pinyin and meanings are mostly from [clem109/hsk-vocabulary](https://github.com/clem109/hsk-vocabulary), with the pinyin matched to CC-CEDICT's and the meanings corrected by hand. Both are under the MIT license, which allows this use.
    - The meanings that were corrected by hand aren't in the repo or shipped with the app.
- **Sounds, pictures and example sentences are left out** for now.

### Word lists

The vocabulary page can add a whole HSK list at once. Levels 1 to 3 of two editions are built into the app, in `crates/core/src/word_lists/`.

| Different words | HSK 2.0 | HSK 3.0 | In both |
|---|---|---|---|
| Level 1 | 150 | 300 | 146 |
| Level 2 | 301 | 497 | 282 |
| Level 3 | 598 | 988 | 565 |

- **HSK 2.0** is the six-level test from 2010, with the lists as revised in 2012. **HSK 3.0** is the newer standard, with the lists of the final syllabus from November 2025. Many copies online have the lists of 2021 instead, which are different.
- **Both are offered, with an explanation**, because either can be the right one.
- **A level includes the ones below it**, and the editions overlap. A word that is already in the vocabulary is left as it is, with its reviews and whether it is ignored.
- **The counts are of different written words.** The official totals are a little different, mostly because they count some words more than once.
- **Nothing is added by accident.** The page shows how many words are new, which ones, who made the list and when it was revised. Then it asks, with the size that the vocabulary would have. The vocabulary is [backed up](#backups) first.
- **Pinyin and meanings come from the dictionary**, as for any word that is added. Where it only says that a word is another one with 儿, such as 面条儿, the meaning is that of the other one, in lookups and on flashcards too. It doesn't have 打篮球 and 踢足球, so the app has its own for those.

**Rights.** The lists were made by the Center for Language Education and Cooperation (formerly Hanban) and Chinese Testing International. They come from copies on GitHub, by [glxxyz](https://github.com/glxxyz/hskhsk.com) and [aixwork](https://github.com/aixwork/hsk-3.0-word-list), but the licenses there can only cover those authors' own work. The official site's [legal notice](https://www.chinesetest.cn/legal-notice) allows reproducing its contents, with their source, as free public information. Decided on 2026-12-29: including the bare words and levels, with credit, is fine for a free, open-source learning app. **It has to be settled properly before the app is ever charged for.**

### Backups

The vocabulary can be backed up from the settings, and any backup can be restored there. This is for taking back a big change, such as adding a long list of words.

- **A backup is the whole database**: words, reviews, lookups and the scheduler's settings. Stories and spending aren't part of it.
- **Restoring asks first**, and says how many words there would be and how many there are now. Reviews since the backup are gone from the vocabulary afterwards.
- **Restoring backs up the current vocabulary first**, so it can be taken back too. If that backup fails, nothing is restored.
- **An update backs up the vocabulary first.** When a new version of the app stores it in another way, the backup still has the old one. If the backup fails, nothing is updated, and the vocabulary can't be used until that is solved. An update that fails leaves no backup, because nothing has changed. Restoring such a backup runs the same update again, so after a faulty one it only helps once the app is corrected.
- **A damaged vocabulary can often be replaced.** The page lists the backups even if the current words can't be read. The exception is when an update couldn't back it up: then the page only says why, because restoring wouldn't work either. But a restore is refused if the file is so damaged that it can't be opened and copied.
- **A backup is checked before it is used.** One from an older version is brought up to date in a copy. One that is damaged, or from a newer version, is refused. SQLite then replaces everything in one transaction, so a crash can't leave half of it.
- **They are ordinary database files**, in a folder beside the vocabulary that is named after it, such as `vocabulary-backups` for `vocabulary.sqlite`. So tests have their own. The name of a file has its time and the reason for it: `2026-12-29T14-40-17-120Z_asked.sqlite`.
- **A practice that was started before a restore goes on** with the words that are still there.

They are on the same disk, so they don't help if that is lost. Old ones aren't deleted, and none are made on a schedule.

### History

Every story and its conversation is kept, in the `history` folder in the app's data directory. A chat is one JSON file, with the story and every message after it. Each has an ID, its time in UTC, and the model that wrote it.

- **Files are named so that sorting them sorts the chats.** They are in a folder per month and begin with the time the chat started, such as `2026-12/2026-12-26T14-40-17Z_<id>.json`. The newest chats can be found without opening the rest.
- **There is no index or database beside them**, so nothing can disagree with the files. If listing them ever gets slow, one can be added.
- **A chat starts when its story arrives, and that time never changes.** It last changed when its newest message was added. That isn't stored separately.
- **A message is saved when it is sent**, before the reply arrives, so quitting during the wait doesn't lose it. "Edit message" removes it again.
- **A save replaces the file only once the new one is complete**, so a crash can't damage a chat.
- **Failing to save never loses the answer.** It is only logged, and the next save of that chat includes what was missed.
- **Tests are kept apart.** With the mock backend or `CHINESE_PRACTICE_CONTEXT=test`, chats go to the `history-test` folder instead.
- **An unreadable file is skipped and logged**, never changed or deleted, and the other chats aren't affected. The same goes for one from a newer version of the app, or a copy under another name.
- **The options of the story are saved too**, because its replies need them. Chats from before there were options count as standard Mandarin.
- **What the story was made from is saved** since 2026-12-31: the premise, and the exact text that the model was sent. That text is only a record. Replies are asked for with the prompts that the app has by then.
- **The format has a version number**, in each file. Opening an older chat never changes its file, and saving it writes the newest number. Until 2026-12-29, a chat could keep its old number with newer fields, so the number doesn't rule those out. The options made it 2, the review words that the story was asked for made it 3, the practising of its words made it 4, and the levels of [difficulty](#difficulty) made it 5. Chats without levels count as HSK 1 and Beginner, the closest to how their stories were asked for. For less than an hour, a 4 only had the time of the practising, as `practised`. Such a chat counts as finished. What the story was [made from](#how-a-story-was-made) made it 6, and the pack that its ideas came from made it 7. A premise in the user's own words made it 8, the [construction](#constructions) to practise made it 9, and that construction's flashcard made it 10. Summaries can be added when they are needed.

`CHINESE_PRACTICE_HISTORY` names a different folder to use.

### Spending record

What the app spends is kept in a file of its own, `spending.sqlite` in the app's data directory. Switching vocabulary databases must not change or hide it. It is never in git either.

Its one table, `expenses`, has a row per OpenRouter request: time (UTC), cost in US dollars as OpenRouter reports it, the model asked for, the action (`initial story` or `conversation`), and the context (`actual usage` or `test usage`). More actions and contexts can be added. No keys, prompts or messages are stored.

- **Unusable answers count**, such as one that was cut off, because they still cost money.
- **An unknown cost is stored as unknown, not zero.** This happens when the answer arrives without a cost, or the connection fails or times out after the request was sent.
- **Requests that OpenRouter turned away aren't recorded**, unless it reports a cost for them.
- **Quitting while a request is waiting leaves no record of it**, though it may still be charged.
- **Tests count too**, as `test usage`, so that the page shows everything the key has spent. The examples always record it, and the app does when it is started with `CHINESE_PRACTICE_CONTEXT=test`.
- **Failing to save a record never loses the answer.** It is only logged.

Before an update changes how the record is stored, it is copied to `spending-backups` beside it, as the vocabulary is. There is nothing about that in the settings, and no way to restore it there. The copy is an ordinary database file. If it can't be made, the record isn't updated, and new costs are only logged until that is solved. Decided on 2026-12-29.

The mock backend records nothing. `CHINESE_PRACTICE_SPENDING` names a different file to use, for trying out changes to the record itself.

**The spending page** charts the last 30 days, 12 weeks or 12 months, optionally split by model, action or context. It can also show one context on its own. The table below the chart has a column for each context shown, even one with nothing in it. `core` does the adding up and the UI draws the result. Days follow the computer's time zone, and weeks start on Monday. A model keeps its color in every view. There are eight colors, and models beyond the first eight are shown together as "Other". With the mock backend the page shows made-up numbers and says so.

### Language data

Splitting text into words and looking words up need free data, which the app downloads instead of carrying with it. It is separate from the vocabulary database, so switching databases doesn't change it or download it again.

| Data | Used for | Version |
|---|---|---|
| CC-CEDICT, from MDBG | The list of words, pinyin and English meanings | The newest on the day of the download |
| Unihan, from unicode.org | How common each reading of a character is. Only the fields `kHanyuPinlu` and `kTGHZ2013` are kept | 18.0.0 |
| jieba's `dict.txt`, from GitHub | Word frequencies, for choosing between possible splits | One fixed commit |

- **It is downloaded in the background when the app starts**, if it isn't there yet. The app works without it, and only features that need the data wait for it.
- **After a failure**, the app tries again at the next start, when [study mode](#study-mode) is turned on, when a story with review words arrives, or when a word list is chosen, and Settings has a button for trying sooner. Only the missing files are downloaded, and one website that fails doesn't hold up the others.
- **A file is saved under its real name only once it is complete and checked.** Unihan and jieba's list must match a known checksum. CC-CEDICT changes nearly every day, so it relies on the checksum inside its gzip file.
- **There are no automatic updates yet.** Deleting the `language` folder in the app's data directory fetches everything again.

`CHINESE_PRACTICE_LANGUAGE_DATA` names a different folder to use, for trying out the download.

**Credits** are on the acknowledgements page in Settings, and listed in `crates/core/src/credits.rs`. The language sources come with their license texts. Below them are the libraries the app uses directly, by name and license, and a test checks that no Rust library is missing. The libraries that those use in turn aren't listed yet.

## Splitting text into words

Chinese is written without spaces, so finding its words takes a dictionary and some judgment. `Splitter` in `core` uses `jieba-rs`, set up like this:

- **Its words are CC-CEDICT's**, so that nearly every word it finds can also be looked up. In a trial, 9% of the words found with jieba's own list couldn't be.
- **The frequencies are jieba's**, for choosing between possible splits. Words it has none for get the lowest one.
- **It doesn't guess at unlisted words.** Guessing finds some names, but also joins words that don't belong together, such as 他长.
- **A small rule corrects numbers**, where jieba goes wrong most often: 两|个|人 instead of 两|个人, 十|年|前 instead of 十|年前, 第一|个 instead of 第|一个, and 十|分钟 instead of 十分|钟.

The pieces always add up to the original text, and each is marked as a Chinese word or as something else. No model is involved. In study mode, the words of the [vocabulary database](#data) that CC-CEDICT doesn't have are added too, and are preferred to their parts: 打篮球 stays whole if it is in the database.

**Known mistakes:** names come apart (小|明), some words are cut finer than ideal because CC-CEDICT doesn't list them (睡|不|着), and some ambiguous text is split wrongly. Whatever uses the splits should tolerate this. To see how a text is split, pipe it into `cargo run -p chinese-practice-core --example split`, which doesn't use the vocabulary database.

## Looking words up

`Dictionary` in `core` takes a simplified word and returns its entries from CC-CEDICT, each with its pinyin (with tone marks) and its English definitions.

**Every reading is returned, and the reader works out which one fits.** Doing that from context is part of learning, so the app doesn't guess. 长 gives both cháng (long) and zhǎng (to grow), each with its own definitions. The vocabulary database still counts it as one word.

**The likeliest entry comes first**, because CC-CEDICT's own order isn't by use. In order of priority:

1. A list of corrections made by hand, in `crates/core/src/dictionary/first.rs`. It was made by reading through the 330 commonest single characters and 230 commonest longer words that have several entries. It covers mistakes of the rules below, such as 长, 东西 and 佛.
2. Names (CC-CEDICT writes them with a capital letter), entries that only say "variant of", and readings of single characters that Unihan's `kTGHZ2013` doesn't list as standard come after all others.
3. For single characters, how often each reading occurs, from Unihan's `kHanyuPinlu`.

**A word that isn't in the dictionary** falls back to its characters, each looked up by itself. The answer says which of the two it is, so that the app never passes off the parts as the word. If none of the characters is there either, the answer is "not found". This should be rare, because the splitter takes its words from the same dictionary.

To see what a word gives, run `cargo run -p chinese-practice-core --example look_up -- 长`.

## Study mode

The chat has two modes, and the **ā** button at its top right switches between them. The button stays lit while study mode is on. The mode carries over to other chats until it is turned off or the app is quit.

- **Normal mode** is plain text, to select and copy as usual. The app always starts in it.
- **Study mode** underlines every Chinese word that the dictionary has. Clicking one, or tapping it on an iPhone or iPad, shows its pinyin and meanings in a panel. A word that only the vocabulary database has is shown as it is there. This covers the story and its title, the user's messages and the replies, but not the box for typing.

How it works:

- **All readings of a word are shown**, [likeliest first](#looking-words-up). For a longer word, its characters come below it, each with its own readings. They help with learning, and with words that were split wrongly.
- **Text can't be selected in study mode**, so that a click that moves a little isn't taken for a selection. This may change if it turns out to be a nuisance.
- **The panel is there as soon as the mode is on**, so that the text doesn't move at the first click. It is beside the text, or below it in a narrow window.
- **A solid underline means that the word is in the [vocabulary database](#data)**, and a dotted one that it isn't. The panel says so too. This only informs: an unfamiliar word is not an error. In a 东北话 story, many words won't be in the database.
- **The underlines are faint**, because nearly every word has one. They don't change the text, and pinyin only ever appears in the panel.
- **If the language data isn't there**, turning the mode on waits for the download, or starts it again if it failed.

`Study` in `core` does the splitting and looking up. The app loads the dictionary in the background when it starts, so that it is usually ready before the first story is, and keeps it in memory. Each word that is chosen is recorded in the [vocabulary database](#data), with the time and the ID of the story or message it was in. Clicking the word that is already chosen isn't a new lookup, but coming back to it after another word is. A failure to record one is only logged.

## The stories screen

The app opens to a sidebar of past chats beside the new-story screen. Starting the app never asks for a story, because that takes time and money. Only "Write story" does.

**The new-story screen** has the options for the next story and the "Write story" button. The options are the [pack of story ideas](#story-ideas) or a [custom prompt](#story-ideas), the [dialect](#dialects), the [difficulty](#difficulty) of the vocabulary and of the grammar, and the number of [review words](#practising-words). "New story" in the sidebar leads here and asks for nothing by itself.

- **How many words are [up for review](#practising-words)** is shown above the options, with due and new ones counted separately. It is counted again every minute, and when the window gets the focus.
- **The options are remembered** after the app is quit, unlike the model, so that they don't have to be set every day. A change is saved when it is made, in `story-options.json` in the app's data directory. The first time, it is standard Mandarin with HSK 1 vocabulary, Beginner grammar and 5 review words.
- **Each level says what it does** in a tip, and a short paragraph below sums up the two that are chosen. It warns that models don’t always keep to them.
- **A problem with that file never stops a story.** Whatever can't be read, or isn't known to this version, has its default.
- **Tests are kept apart.** With the mock backend or `CHINESE_PRACTICE_CONTEXT=test`, the file is `story-options-test.json`.
- **A chat keeps the options its story was written with.** One in a dialect says so under its title.
- **If a story fails**, the error is shown here, and the options can be changed before trying again.

**The sidebar** lists every saved chat by its story's title, under a heading for the day it started, newest first. A day can be collapsed. A chat whose [practice](#the-flashcards) is finished has a check mark and a fainter title. [Words](#the-vocabulary-page), Settings and Quit are at the bottom.

- **One story is written at a time.** Meanwhile, the top of the list says so. When the story arrives it is opened, unless the user has gone to another chat, and then it only appears in the list. If it fails, the same place says so and leads back to the new-story screen.
- **Hiding the sidebar leaves a thin strip of icons**, for showing it again, New story, Words, Settings and Quit. In a narrow window it is always the strip, and the full sidebar opens over the text.
- **Leaving a chat interrupts nothing.** Its reply still arrives, and unsent text stays with it until the app is quit. This also goes for leaving for Settings, and coming back shows the chat that was open.
- **A chat opens at its newest message**, or where it was left if it has been open before.
- **A message that never got a reply** can be sent again or edited, even after a restart.
- **Nothing else about the screen is saved.** After a restart no chat is open, every day is expanded and the sidebar is shown.

Times aren't shown in the list. Deleting, renaming and searching chats aren't built.

### How a story was made

Decided on 2026-12-31. A page shows what a story was made from: who, where and what happens, the pack they were drawn from or the user's custom prompt, its review words and options, the model, and everything the model was told, word for word. It is there to find out which idea led to a good or a dull story.

- **It isn't prominent**, because the situation can give the plot away. It opens by right-clicking a story in the sidebar, or with a small button on the open story, which is easier to find and works with the keyboard.
- **It takes the place of the story's text**, and going back returns to the story as it was left.
- **Older stories say that it wasn't kept**, and still show their words and options.

### Story ideas

Decided on 2026-12-31. A story's premise is drawn from three lists that the user can change: who, where and what happens. The lists are sorted into packs, and a story draws only from the pack that is chosen for it, so that it can be on a theme without going stale.

- **The pack is chosen on the new-story screen**, one at a time, and is remembered like the other options. If it can't be used, the first pack that can takes its place, until it is back.
- **The packs are edited on a page that opens from the settings**, because that is rarer than writing a story. They can be created, renamed and deleted. Deleting a pack asks first, because all its ideas go with it, and can be undone as well.
- **The app comes with four packs**: Default, Travel, Restaurant and Domestic Life. They can be changed and deleted like the user's own. Ideas from before there were packs are in Default.
- **Packs don't affect each other**, so the same idea can be in several.
- **A new pack is empty.** It can't be chosen until each of its lists has an idea. At least one pack always can be.

- **Ideas can be added, edited in place and deleted.** Each change is saved at once and counts from the next story. A deletion can be undone until the next change.
- **An example shows how the ideas read in the prompt**, because a place needs its "in a" or "at the". After an idea is written, the example has it. No model is called.
- **Blank ideas and exact duplicates are refused**, and a list that has ideas keeps at least one. Two packs can't have the same name.
- **They are kept in `story-ideas.json`** in the app's data directory, with a format number. Tests use `story-ideas-test.json`, as for the options.
- **The ideas that come with the app are only where the lists start.** Once something was changed, an update never changes the user's packs. "Add back the originals" adds the ideas that are missing from a pack, and a deleted pack can be added back whole.
- **A problem with that file never stops a story**, which then gets one of the originals. The page says what is wrong, and doesn't overwrite the file. Starting over keeps it under another name.
- **Only the premise can be edited, not the rest of the prompts.** Those are replayed with every reply, so a change would also reach old chats.

**A custom prompt** is the last choice after the packs, and shows a text box for what the story should be about.

- **It replaces only who, where and what happens.** The level, length, dialect, review words and construction are asked for as always.
- **It belongs to one story.** It is saved with the chat, but not among the options. Afterwards the box is empty and the last pack is chosen again. If the story fails, the text stays.

There is no way to switch an idea off without deleting it, and a story can repeat an idea of the last one. The review words add variety too.

## The vocabulary page

It lists the words of the [vocabulary database](#data) with their pinyin and meaning, in the order they were added unless they are sorted. It opens from "Words" in the sidebar, and the [word lists](#word-lists) open from it.

- **Words and [constructions](#constructions) are two tabs of it**, decided on 2027-01-01. Both are the same table, `Listing.svelte`, with the same search, counts, forecast and sorting. Each tab keeps its search and its place while the other is open. The rest of this section is about words, and most of it holds for constructions too. What doesn't is next.
- **Constructions have no checkboxes.** There are few of them, so they are only ignored one by one, in the panel of the one that was clicked. That also shows the note and the example, but not when it was looked up, because constructions can't be. There is no list of only the ignored ones, which come last when sorted by next review.

- **One search box** finds characters, pinyin and English. Pinyin can have tone marks or not, and spaces or not. It is matched from the start of a syllable, and English from the start of a word, so "cat" doesn't find "education". Exact matches come first, unless the list is sorted.
- **When a word is due** is shown beside it. Choosing a word also shows its readings and meanings as in [study mode](#study-mode), its [state](#practising-words), the time it is due, and when it was looked up.
- **Counts and a forecast** are at the top, decided on 2026-12-29. The counts are the words that are new, due now, due in the next 7 days and due later. The forecast has a bar for each of the next 14 days, starting tomorrow, with how many words come due. It can be folded away. It is folded by itself while the window is low, unless the user has folded or unfolded it since the app was started.
    - **They cover the whole vocabulary without ignored words**, whatever is in the search box. `core` does the counting. Days are the scheduler's, so they [start at 4 in the morning](#when-a-word-is-due).
    - **Clicking a count or a bar lists only those words**, also in a search. Clicking it again, or "Show all words", goes back to all of them. It can't be combined with the list of ignored words.
    - **They are counted again** every minute, when the window gets the focus, and after words are ignored.
    - **The forecast shows only when each word is due next.** Reviews done in the meantime will add more.
- **The list can be sorted by next review**, by clicking the header of that column: soonest first, then latest first, then unsorted again. Soonest first starts with the new words, then those longest overdue. Ignored words are never up for review, so they come last either way. This is only the order of the list, and [stories still choose](#practising-words) due words before new ones.
- **Words can be ignored**, one by one or all the selected ones at once, which will leave them out of practice. "Undo" takes back the last change, and only for the words that it changed. Ignored words stay in the list with a label, and can be listed by themselves to stop ignoring them later. They still count as being in the vocabulary in study mode.
- **Changing the search clears the selection**, so that words out of sight are never ignored by accident.
- **A long list is drawn in parts** while scrolling, so that thousands of words stay quick. "Select all" still covers all of them.

Words are added when [practising a story](#the-flashcards), or as a whole [list](#word-lists). Editing and deleting them isn't built.

## Architecture

```
crates/core    All logic: database, word selection, prompts, checking, model calls
crates/cli     Runs core from a terminal: generate stories, compare models
src-tauri      Thin layer: exposes core functions as Tauri commands
ui             TypeScript + Svelte: draws screens, holds no rules
```

`core` does not depend on Tauri. It can be tested without a window, and the iOS app will reuse it unchanged.

The UI has a small set of tests that run its screens against a fake backend. They cover what the screens do, not how they look. The data types in `api.ts` are still kept in step with Rust by hand.

A `Session` in `core` holds the chats in use, so the UI only sends new messages. It lists all the saved ones by the day they started, in the computer's time zone, and reads one from disk when it is opened. Opening a chat changes nothing about it, and continuing one doesn't move it in the list. Every request names its chat, so a late reply is always saved to the one it belongs to. A message that got no reply stays last in its chat until it is retried or taken back, and nothing else can be sent there meanwhile. Retrying while a reply is on its way waits for that one instead of asking twice.

The UI starts with three commands: `get_story`, `send_message` and `quit`. Milestone 2.6 adds commands to retry a message, take one back, and list and open chats. Milestone 2 adds commands to check for, save and remove the API key, to list and choose models, and to add up spending. Milestone 2.7 adds commands to read and save the story options. More arrive as milestones need them. `crates/cli` arrives when we first need it, to compare models.

| Choice | Pick | Why |
|---|---|---|
| Database access | `rusqlite`, with SQLite bundled | The official Tauri SQL plugin is built to run queries from the frontend, which is the opposite of what we want |
| Word splitting | `jieba-rs`, with CC-CEDICT's words. See [Splitting text into words](#splitting-text-into-words) | Runs offline, pure Rust. It will make mistakes, so checks should tolerate them |
| Dictionary | CC-CEDICT, [downloaded once](#language-data) | Pinyin and meanings without asking the model. Free, but needs attribution |
| Model calls | [OpenRouter](https://openrouter.ai), over plain HTTP | One key, one bill and one integration for models from many companies. See [Choosing a model](#choosing-a-model) |
| API key | macOS Keychain | Never in the database or the repo. The UI can send a new key but never gets the saved one back |

### Choosing a model

Model calls go through one Rust trait, so providers are swappable. The first implementation is a mock that returns canned text (milestone 1). Milestone 2 adds OpenRouter and a model switcher.

**Provider: OpenRouter.** It resells models from many companies at their own prices, so switching models only means changing a name. It charges a 5.5% fee on card purchases ($0.80 minimum), and conversations pass through a middleman. Credit is prepaid, and a key can have its own spending limit, so costs are capped. A Claude Pro or ChatGPT subscription doesn't cover API use.

**Default model: Claude Sonnet 5.6**, since 2026-12-26. A fluent speaker liked its stories best, along with those of GPT-6.2 Sol, and Haiku 5.5's least (see [Dialects](#dialects)). Before that it was Haiku, which is far cheaper. In the trials for milestone 2 Haiku's stories were readable and varied, though some had small slips in logic and most used more than HSK 1 words. The switcher makes trying another model easy.

**The model switcher** is a small dropdown in the lower right of the stories screen, with or without a chat open. It is kept quiet because changing the model should be rare.

- **A choice lasts until the app is quit.** The app always starts with the default, so that an expensive model can't stay on unnoticed.
- **Changing the model mid-conversation keeps the conversation.** The new model gets the whole history and answers from the next message on. A request that is already waiting is finished by the model it was sent to. After a failure, "Try again" uses the model chosen now.
- **The list is in `crates/core/src/model.rs`**, and adding a model means adding one entry. It holds Claude Haiku 5.5, Claude Sonnet 5.6, Claude Opus 5.6, GPT-6.2 Sol, Gemini 3.8 Flash and Qwen4-Max.
- **DeepSeek V4 Pro was left out.** Tried on 2026-12-25, 4 of its 7 stories failed. It often reasons for thousands of tokens even at low effort, until the answer is cut off, at up to $0.027 a story.
- **Qwen4-Max runs with reasoning off**, unlike the others, because it could use up the whole answer reasoning. See [below](#qwen4-max-without-reasoning).

**Reasoning: on, at low effort**, for stories and replies, except with Qwen4-Max. Each model's reasoning and token limit are kept with its entry in `model.rs`. Tried on 2026-12-24 with Haiku 5.5, on 14 stories each with it off and at medium, and 45 at low, while the prompts were being adjusted:

| Reasoning | Stories | Time per story | Cost per story |
|---|---|---|---|
| Off | More muddled plots and harder words. One of 14 came back empty | 2–3 s | $0.0002 |
| Low | Plots mostly make sense. None failed | 5–15 s | $0.001 |
| Medium | No clear gain over low. One of 14 was unreadable | 10–17 s | $0.0015 |

At low effort the model skips reasoning for most replies, so they still take 1–3 seconds. Replies were also fine with it off, but using a model's setting for both stories and replies is simpler, and some models the switcher might offer don't allow turning it off.

<a id="qwen4-max-without-reasoning"></a>**Qwen4-Max without reasoning.** At low effort its stories were often cut off. Tried on 2026-12-27, with the same premises for each setting:

| Reasoning | Limit | Stories | Finished | Time | Reasoning tokens | Cost per story |
|---|---|---|---|---|---|---|
| Low, as before | 8,000 | Standard | 7 of 10 | 60–108 s | 4,266–8,000 | $0.028 |
| Low, as before | 8,000 | 东北话 | 8 of 8 | 24–48 s | 1,431–3,090 | $0.012 |
| Capped at 2,000 | 8,000 | Standard | 4 of 5 | 68–100 s | 5,100–8,000 | $0.028 |
| Capped at 2,000 | 8,000 | 东北话 | 10 of 10 | 19–57 s | 1,170–3,631 | $0.011 |
| Low | 32,000 | Standard | 6 of 6 | 52–128 s | 3,851–9,306 | $0.026 |
| Low | 32,000 | 东北话 | 8 of 8 | 23–67 s | 1,404–5,565 | $0.013 |
| Off (now) | 8,000 | Standard | 10 of 10 | 2–4 s | 0 | $0.001 |
| Off (now) | 8,000 | 东北话 | 10 of 10 | 3–6 s | 0 | $0.002 |

- **Every failure had spent all 8,000 tokens on reasoning**, before writing a word of the story. The log shows this, as "8000 out (8000 reasoning)".
- **It counts.** In the reasoning that was read, it drafts the story, counts the characters or checks each word against HSK 1, changes something and starts again. The standard request has more rules of that kind than the 东北话 one, and takes about two and a half times the reasoning.
- **A cap on reasoning isn't kept.** With a cap of 2,000 tokens it used up to 8,000.
- **A higher limit works, but slowly.** Every story finished, but a standard one took a minute or two. One needed 128 seconds, and the app gives up after 120.
- **Without reasoning the plots are weaker.** Some standard stories have endings that don't follow. That is the price of getting a story every time, in seconds.

These are OpenRouter's prices on 2026-12-24. The monthly figure assumes one story and 10 replies a day, averaging 2,500 input and 800 output tokens per call, including reasoning.

| Model | Price per 1M tokens (in / out) | Estimated month |
|---|---|---|
| Claude Haiku 5.5 | $0.10 / $0.50 | $0.20 |
| DeepSeek V4 Pro | $1.32 / $3.96 | $2.10 |
| Qwen4-Max | $1.43 / $4.28 | $2.30 |
| Gemini 3.8 Flash | $0.83 / $4.13 | $1.80 |
| Claude Sonnet 5.6 (default) or GPT-6.2 Sol | $2 / $10 | $4.30 |
| Claude Opus 5.6 | $4 / $20 | $8.60 |

The two at $2 / $10 don't cost the same in practice. On 2026-12-26 each wrote five standard stories and gave one reply to each:

| Model | A story | A first reply |
|---|---|---|
| Claude Sonnet 5.6 | $0.014 | $0.0034 |
| GPT-6.2 Sol | $0.003 | $0.0018 |

Sonnet reasons for 700 to 1,100 tokens before a story, where Sol didn't at all. It also counts the same prompt as more tokens, and writes longer replies. With one story and 10 replies a day, and replies that cost more as the chat grows, that comes to about $1.90 a month for Sonnet and $0.90 for Sol. The table above assumes longer calls.

Stories are given review words since milestone 4. The next comparison is of several models on the same premises and words, with 5 words and with 10. The example `review_words` runs it: it measures how often each one uses every word at least twice, and saves the stories without names, to be read blind. Record actual tokens and cost. Include at least one model that isn't Claude. Claude drafted this document, so its preference shouldn't count for much.

### What the model is asked for in milestone 2

The first message is a story at the chosen [level](#difficulty), which was always HSK 1 at first, plus conversational glue (the small words that hold sentences together). After that it is an ordinary conversation, probably in English, and the model knows its first message was a story.

**The prompts are plain text files** in `crates/core/src/prompts/`, one for each piece, and they are built into the app. `prompts.rs` beside that folder puts the pieces together, and the code that calls the model only sends the result. A piece can have named placeholders, such as `{{place}}`, and the tests fail if one is misspelled, missing or left unfilled. To read everything a model is told, run `cargo run -p chinese-practice-core --example prompts`. It needs no key and costs nothing.

Rust adds a random premise (who, where and what happens) to each story request, drawn from the [story ideas](#story-ideas), unless the user wrote a custom prompt instead. The request is otherwise the same every time, and without a premise nearly every story was about a grandparent or a pet, even when the prompt asked for variety. This is a small early piece of step 3 in [How a story gets made](#how-a-story-gets-made). It doesn't remember earlier stories.

**The review words** are a paragraph of their own between the request and the premise, in the language of the request. It asks for each word at least twice, and says that they are allowed however hard they are, and don't count towards the limit on harder words. The conversation isn't told about them. The app's log says how often the story used each one. No fluent speaker has read the 东北话 version of the paragraph yet.

### Difficulty

Two options say how hard a story can be. Each level is a paragraph of the story request, in `words/` and `grammar/` in each dialect's folder. To add one, add it to `WordLevel` or `GrammarLevel` in `options.rs` and its files to `prompts.rs`.

| Vocabulary | What the model is told |
|---|---|
| Extremely basic | The commonest words, roughly the easier half of HSK 1, and at most three harder ones |
| HSK 1 (default), HSK 2, HSK 3 | The words up to that level (300, 500 or 1,000), and at most three harder ones |
| No restrictions | The words a native speaker would use, without looking for rare ones |

| Grammar | What the model is told |
|---|---|
| Beginner (default) | 16 to 20 short sentences, joined with words such as 因为 and 但是, mostly without 把 and 被 |
| No restrictions | Whatever a native speaker would write |

- **The levels are those of HSK 3.0**, decided on 2026-12-29 because its lists are longer. Until then, every standard story was asked for with the 150 words of old HSK 1.
- **The model isn't given a list**, not even for "Extremely basic", where a fixed list could make the stories stilted.
- **The length stays at about 200 characters.** How many sentences that makes depends on the grammar.
- **In 东北话, the words should be about as hard as the HSK level**, because the lists have few dialect words. The request says that words such as 寻思 and 瞅 count as hard ones. Stories still use some of them, also at the lowest levels.
- **The conversation keeps to the levels too**, where it uses Chinese. The request is replayed with every reply, so the system prompt only refers to it.

**How well it works.** On 2026-12-29, Sonnet 5.6 wrote 30 stories at different levels. There were two more levels of grammar then, "Extremely basic" and "Intermediate". The table has how many different words of each story aren't in the list of HSK 1, nor made of words that are:

| Vocabulary | Grammar | Standard | 东北话 | 东北话, final wording |
|---|---|---|---|---|
| Extremely basic | Extremely basic | 15, 8 | 44, 29 | 31 |
| HSK 1 | Beginner | 18, 24 | 29, 30 | 41 |
| HSK 1 | Intermediate | 26, 26 | 60, 38 | 47 |
| HSK 2 | Intermediate | 28, 35 | 53, 46 | 44 |
| HSK 3 | Intermediate | 46, 47 | 56, 54 | 44 |
| No restrictions | No restrictions | 69, 65 | 56, 66 | 59 |

- **The levels differ, but no story keeps to "at most three" harder words.** Most of the extra ones are common, such as 着, 就 and 快, and names count too.
- **The levels of 东北话 are closer together**, partly because everyday words such as 啥 and 咋 are in no list. The final wording says that dialect words count as hard. It has only one story for each level, and wasn't better at every one, so 东北话 may need more work.

**What a fluent speaker said.** They read some of the 东北话 stories. The stories do get harder from level to level, which works well, though the levels don't obviously match any exact vocabulary. One sentence, in a story with HSK 2 words and Intermediate grammar, made no sense: "哎，这句还挺像" doesn't say what it is like.

**So there are only two levels of grammar.** Asking for Intermediate may have made the model try to be too clever, though one sentence doesn't prove that. Two levels are also more realistic. No stories have been written yet with Beginner grammar and extremely basic, HSK 2 or HSK 3 words.

`cargo run -p chinese-practice-core --example stories -- 2 levels standard dongbei` writes such stories at the levels there are now, and lists their harder words. With `reply`, it shows a reply to each story too.

### Dialects

A story can be in standard Mandarin or in 东北话, the dialect of the Northeast. Each has a folder in `crates/core/src/prompts/`, with its own story request and its own line on how to write Chinese in the conversation. To add a dialect, add it to `Dialect` in `options.rs` and its files to `prompts.rs`.

- **The 东北话 request is written in Chinese, and separately from the standard one.** It asks for a story that is thought up in 东北话, as if told at home, and for plain words wherever a dialect word is doubtful. It gives no list of dialect words.
- **It follows the same [levels](#difficulty)**, since 2026-12-29. Before that it named no HSK level, and the stories were too hard. The review words are asked for in the same way as in a standard story.
- **The conversation follows the story's dialect**, including after a restart, because the options are saved with the chat.
- **Every chat welcomes questions about dialect**, also one in standard Mandarin.

**What a fluent speaker said, on 2026-12-26.** The first version was the standard request with a paragraph about dialect and a list of words. Its stories, from Haiku 5.5 and Sonnet 5.6, read like standard Mandarin with some words looked up and replaced. For the new version, the speaker judged one story from each model, without knowing which was which. All had the same premise.

| Model | Reasoning | Time | Verdict |
|---|---|---|---|
| GPT-6.2 Sol | low | 4 s | Idiomatic, makes sense, good quality |
| Claude Sonnet 5.6 | low | 8 s | Idiomatic and funny |
| DeepSeek V4 Pro (0813) | off | 2 s | Good, with one small slip in logic |
| GPT-6.3 Astra | low | 8 s | Idiomatic, but the ending doesn't add up |
| Qwen4-Max | off | 4 s | The same |
| DeepSeek V4.1 Flash (1214) | low | 12 s | Weak logic and odd sentences |
| Claude Haiku 5.5 | low | 17 s | Doesn't make sense, and little dialect |

One story each is little to go on. But the dialect is no longer the main problem, and the logic of the plot is. The request was then extended with advice on that. With it, Sol, Sonnet and Haiku wrote five stories each with random premises, and all 15 were complete. No fluent speaker has judged those.

**Haiku's stories still have little dialect.** With the final request, the developer's coding agent, which isn't a fluent speaker, read 10 stories from Haiku and 12 from Sonnet:

- **Sonnet:** all 12 use dialect throughout, in the narration and the speech, and are simple enough to follow.
- **Haiku:** the language is simple, but only about 2 of the 10 have dialect throughout. Most are standard Mandarin with an occasional 瞅 or 寻思, and at least two have plots that contradict themselves.

So Haiku is a poor choice for 东北话. It stays in the switcher because it is by far the cheapest.

**Having the model edit its own story didn't help.** It mostly put in more dialect words.

**Putting everything into Chinese didn't help.** The instructions, the premise and the notes on what to return are in English, and so is the whole request for a standard story. Some stories seemed translated, so all of it was tried in Chinese. The speaker compared six pairs of stories blind. Each pair had the same premise and the same model, Sonnet or Sol.

- In 东北话, the stories from the partly English prompts were better in all four pairs. The others had more sentences that weren't idiomatic.
- In standard Mandarin, each won one of two pairs. The Chinese request also made Haiku's words harder, until its rule about words was made firmer.

Six pairs is a small test, but nothing in it favoured the change, so it was undone.

**Questions about dialect.** Haiku used to decline some: 2 of 20 when another question came first, and 38 of 40 once it had declined before. With the line that welcomes them, it answered 60 of 60, including 20 where it had already declined.

## Later, but affecting choices now

**iOS.** Tauri 2 targets iOS. Running the app in the iOS simulator is a cheap early check, filed as an issue outside the milestones. "Quit" will be hidden there, because iOS apps don't quit themselves.

**Sync.** A local database on two devices means two vocabularies. The event log makes merging feasible. How the data travels is undecided.

**Speech.** Listening is easy to add: text-to-speech on each message. Speaking is harder than it looks. Speech recognition uses context to guess what you meant, so it can transcribe a wrong tone as the right word and hide the mistake you need to hear about. Real pronunciation feedback needs a dedicated tool, and is a separate project decision.

## Open questions

| Question | Proposal | Decide in |
|---|---|---|
| Does the conversation move into Chinese? | None yet | Later |
| How should it correct you? | The reply stays in character, with corrections shown separately beneath your message | Later |

## Project workflow

GitHub issues and milestones are enough. A project board would be one more thing to keep current, for a team of one.

- **A milestone is something you can newly do**, not a layer of the code. One is active at a time.
- **An issue is one sitting of work.** It says what should be true when it's done. That matters more than usual if an AI is doing the coding.
- **One branch and pull request per issue**, with `Closes #<number>` in the description. CI runs formatting, lints and tests.
- **Three labels:** `bug`, `design` (needs a decision before code), `later`.
- **This document stays current.** A pull request that changes the design edits this file too.
- **Only the active milestone gets detailed issues.** Later ones stay as a line here until we reach them.

## Milestones

GitHub holds the current issues. This is the overview.

1. **Hello world.** The app opens to "Get story" and "Quit". "Get story" opens the chat with one of about 10 hardcoded Chinese stories, chosen at random. You can type, and it answers with more canned text. No AI, no database.
2. **Real AI.** Connect OpenRouter behind the same interface, with Claude Haiku 5.5 as the default (Sonnet 5.6 since milestone 2.7). Write the story and conversation prompts, store the API key, add a model switcher we can extend, and show what the app has spent.
   **2.5. Understanding the text.** Split Chinese text into words, look up each word's pinyin and meanings, and let the reader see them in [study mode](#study-mode). Later milestones build on this.
   **2.6. Story history.** Keep [every story and its conversation](#history). A sidebar lists past chats by day, and any of them can be reopened and continued.
   **2.7. Story creation options.** Choose what kind of story to get, starting with standard Mandarin or 东北 dialect. The [prompts](#what-the-model-is-asked-for-in-milestone-2) move into template files first.
3. **Word lists.** Build the [vocabulary database](#data), fill it [once](#filling-the-database) from Anki decks, and add a page for looking through the words. Show which words of a story are in it.
4. **Word scheduling.** Work out which words are [up for review](#practising-words), and ask for a few of them in each story. Afterwards, words that aren't in the database can be added, and flashcards drill the story's words.

**After that, in no fixed order:** corrections, listening and speaking, iOS, and sync.
