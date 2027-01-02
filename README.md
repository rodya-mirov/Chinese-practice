# Chinese Practice

A desktop app for practising Chinese through short stories and conversation, built in Rust with [Tauri](https://tauri.app). See [docs/DESIGN.md](docs/DESIGN.md) for the design and milestones.

## Setting up a Mac

1. Install Xcode from the App Store and open it once to finish its setup. The command line tools alone are enough for the desktop app, but not for iOS.
2. Install [Homebrew](https://brew.sh), then Node and the GitHub command-line tool:

   ```bash
   brew install node gh
   ```

3. Install Rust with [rustup](https://rustup.rs), then add the iOS targets. They aren't used until the iOS simulator check.

   ```bash
   rustup target add aarch64-apple-ios aarch64-apple-ios-sim
   ```

4. Install the Tauri command-line tool. This compiles it, which takes a few minutes.

   ```bash
   cargo install tauri-cli --version "^2" --locked
   ```

5. Open a new terminal and check that both of these print a version:

   ```bash
   node --version
   cargo tauri --version
   ```

## Running the app

From the repository root:

```bash
npm --prefix ui install
cargo tauri dev
```

### The API key

Stories and replies come from an AI model through [OpenRouter](https://openrouter.ai), which needs an account with some credit.

1. Create a key at [openrouter.ai/keys](https://openrouter.ai/keys). Give it a spending limit, so that a mistake can't use up all your credit.
2. In the app, choose "Settings", then "API key", and paste it in.

The key is kept in the macOS Keychain. After the app is rebuilt, macOS may ask for permission to read it again, because it sees a different program.

The terminal shows the model, tokens and cost of each request. The app also keeps a permanent record of costs in `~/Library/Application Support/com.rodya-mirov.chinese-practice/spending.sqlite`. To see charts of it, choose "Settings", then "Spending".

When testing with a real model, say so, and the cost is recorded as test usage instead of actual usage. The examples below always do this:

```bash
CHINESE_PRACTICE_CONTEXT=test cargo tauri dev
```

### The language data

The first time the app starts, it downloads about 17 MB of free dictionary data in the background. It is kept in `~/Library/Application Support/com.rodya-mirov.chinese-practice/language`, and later starts use that copy. "Settings" shows whether it is there, and offers to try again if the download failed.

To try a fresh installation, name an empty folder to use instead:

```bash
CHINESE_PRACTICE_LANGUAGE_DATA=/tmp/language cargo tauri dev
```

### Past chats

Every story and its conversation is kept in `~/Library/Application Support/com.rodya-mirov.chinese-practice/history`, as one JSON file per chat. With `CHINESE_PRACTICE_CONTEXT=test` or canned text, they go to `history-test` beside it instead, which is safe to delete. `CHINESE_PRACTICE_HISTORY` names a different folder to use.

### The vocabulary

Your words are kept in one file, `~/Library/Application Support/com.rodya-mirov.chinese-practice/vocabulary.sqlite`. With `CHINESE_PRACTICE_CONTEXT=test` or canned text, the app uses `vocabulary-test.sqlite` beside it instead, which is safe to delete. `CHINESE_PRACTICE_VOCABULARY` names a different file to use.

To back it up, or go back to an earlier backup, choose "Settings", then "Backups". The backups are files in `vocabulary-backups` beside it, which can be copied somewhere safer.

### Story ideas

Who and what the stories are about can be changed in the app, with "Settings", then "Story ideas". They are sorted into packs, and the new-story screen has a choice of pack. Its last choice, "Custom", is for describing a single story yourself. The packs are kept in `story-ideas.json` in the same folder as the vocabulary. With `CHINESE_PRACTICE_CONTEXT=test` or canned text, the app uses `story-ideas-test.json` instead.

### Changing the prompts

The prompts are plain text files in `crates/core/src/prompts/`. Names in double braces, such as `{{place}}`, are filled in by `prompts.rs` beside that folder. To see everything a model is told, put together, without a key or any cost:

```bash
cargo run -p chinese-practice-core --example prompts
```

The lists of people, places and situations there are only what the app starts with.

What depends on the dialect is in a folder for each, such as `dongbei`. To see its prompts, add `-- dongbei`. In each of those, `words` and `grammar` have the levels of difficulty, such as `-- words=hsk-3 grammar=unrestricted`. To see where a custom prompt goes, add `-- custom`.

To read ten new stories without opening the app, using its saved key:

```bash
cargo run -p chinese-practice-core --example stories -- 10
```

A dialect and parts of models' names can be added, such as `-- 10 dongbei sonnet sol`. Each model writes that many, one after the other, and the key is read only once. `words=hsk-3 grammar=unrestricted` sets the difficulty, or `levels` goes through the levels from the easiest to the hardest.

To compare how well models work the words to practise into a story, with 5 words and with 10:

```bash
cargo run -p chinese-practice-core --example review_words
```

It writes 8 stories with every model on the list. Parts of models' names, a dialect and a smaller number can be added, such as `-- sonnet sol 2`. The stories go to `data/review-words`, and who wrote them is in a separate file, so that they can be judged first. With `-- mock` it uses canned text, without a key or any cost.

To see whether models use a construction naturally, and quote the sentence that has it:

```bash
cargo run -p chinese-practice-core --example constructions
```

It writes 10 stories, each with another construction. A number, models, a dialect, levels and the IDs of constructions can be added, such as `-- 4 haiku dongbei jiushi-ye`, and `mock` works too.

### Adding a model

The models in the dropdown are listed in `crates/core/src/model.rs`. After adding one, get a story and a reply from every model on the list, using the app's saved key. This costs a few cents:

```bash
cargo run -p chinese-practice-core --example models
```

### Without a key

`CHINESE_PRACTICE_BACKEND=mock` uses canned stories and replies, with no key or model requests. The spending page shows made-up numbers:

```bash
CHINESE_PRACTICE_BACKEND=mock cargo tauri dev
```

To try out error handling, add `CHINESE_PRACTICE_MOCK_FAIL_EVERY=2` to make every second request fail (1 means all of them).

## Checks

CI runs these on every pull request. From the repository root:

```bash
npm --prefix ui ci
npm --prefix ui run check
npm --prefix ui test
npm --prefix ui run build
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

The interface tests run the real screens in a simulated page, with a stand-in for the Rust side in `ui/src/testing/backend.ts`. They need no window, network or API key.

The Rust checks need `ui/dist` to exist, which the UI build creates.
