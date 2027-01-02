//! A backend with canned text, for use without a model.

mod canned;
mod expenses;

use std::num::NonZeroU32;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use async_trait::async_trait;

use crate::{Dialect, Message, Model, Provider, ProviderError, Story, StoryOptions, StoryRequest};
use canned::{DONGBEI_STORIES, REPLIES, STORIES};
pub use expenses::made_up_expenses;

pub struct MockProvider {
    delay: Duration,
    fail_every: Option<NonZeroU32>,
    calls: AtomicU32,
    last_story: Mutex<Option<&'static str>>,
}

impl MockProvider {
    /// Long enough to see the app waiting.
    pub const DEFAULT_DELAY: Duration = Duration::from_millis(800);

    /// With `fail_every` set to n, every nth call fails.
    pub fn new(delay: Duration, fail_every: Option<NonZeroU32>) -> Self {
        Self {
            delay,
            fail_every,
            calls: AtomicU32::new(0),
            last_story: Mutex::new(None),
        }
    }

    async fn respond(&self) -> Result<(), ProviderError> {
        tokio::time::sleep(self.delay).await;
        let call = self.calls.fetch_add(1, Ordering::Relaxed) + 1;
        match self.fail_every {
            Some(n) if call.is_multiple_of(n.get()) => Err(ProviderError(
                "The practice backend failed on purpose. Please try again.".into(),
            )),
            _ => Ok(()),
        }
    }
}

#[async_trait]
impl Provider for MockProvider {
    async fn story(&self, _model: Model, request: &StoryRequest) -> Result<Story, ProviderError> {
        self.respond().await?;
        // Chosen after the wait, so "last" means the last story actually returned.
        let mut last = self.last_story.lock().unwrap();
        let stories = match request.options.dialect {
            Dialect::Standard => STORIES,
            Dialect::Dongbei => DONGBEI_STORIES,
        };
        let others: Vec<_> = stories
            .iter()
            .filter(|story| Some(story.title) != *last)
            .collect();
        let story = others[fastrand::usize(..others.len())];
        *last = Some(story.title);
        // None of the stories is written for a construction, so its example is added to the end.
        let sentence = request
            .construction
            .as_ref()
            .map(|construction| construction.example.clone());
        let paragraphs = [Some(story.text), sentence.as_deref()];
        let paragraphs: Vec<_> = paragraphs.into_iter().flatten().collect();
        Ok(Story {
            title: story.title.into(),
            text: paragraphs.join("\n\n"),
            construction_sentence: sentence,
        })
    }

    async fn reply(
        &self,
        _model: Model,
        _options: &StoryOptions,
        _history: &[Message],
    ) -> Result<String, ProviderError> {
        self.respond().await?;
        Ok(REPLIES[fastrand::usize(..REPLIES.len())].into())
    }
}

#[cfg(test)]
mod tests {
    use tokio::time::Instant;

    use super::*;

    fn instant() -> MockProvider {
        MockProvider::new(Duration::ZERO, None)
    }

    #[test]
    fn has_ten_stories_of_the_right_length() {
        assert_eq!(STORIES.len(), 10);
        for story in STORIES.iter().chain(DONGBEI_STORIES) {
            let han = story
                .text
                .chars()
                .filter(|c| ('\u{4e00}'..='\u{9fff}').contains(c))
                .count();
            assert!((100..=150).contains(&han), "{}: {han}", story.title);
        }
    }

    #[tokio::test(start_paused = true)]
    async fn never_repeats_a_story_immediately() {
        let mock = instant();
        let mut previous = mock
            .story(Model::DEFAULT, &StoryOptions::default().into())
            .await
            .unwrap();
        for _ in 0..500 {
            let story = mock
                .story(Model::DEFAULT, &StoryOptions::default().into())
                .await
                .unwrap();
            assert_ne!(story, previous);
            previous = story;
        }
    }

    #[tokio::test(start_paused = true)]
    async fn tells_a_dialect_story_when_asked() {
        let mock = instant();
        let dongbei = StoryOptions {
            dialect: Dialect::Dongbei,
            ..StoryOptions::default()
        }
        .into();
        let mut previous = None;
        for _ in 0..50 {
            let story = mock.story(Model::DEFAULT, &dongbei).await.unwrap();
            assert!(DONGBEI_STORIES.iter().any(|s| s.title == story.title));
            assert_ne!(Some(&story), previous.as_ref());
            previous = Some(story);
        }
    }

    #[tokio::test(start_paused = true)]
    async fn replies_from_the_canned_list() {
        let mock = instant();
        for _ in 0..50 {
            let reply = mock
                .reply(Model::DEFAULT, &StoryOptions::default(), &[])
                .await
                .unwrap();
            assert!(REPLIES.contains(&reply.as_str()));
        }
    }

    #[tokio::test(start_paused = true)]
    async fn waits_before_answering() {
        let mock = MockProvider::new(MockProvider::DEFAULT_DELAY, None);

        let start = Instant::now();
        mock.story(Model::DEFAULT, &StoryOptions::default().into())
            .await
            .unwrap();
        assert!(start.elapsed() >= MockProvider::DEFAULT_DELAY);

        let start = Instant::now();
        mock.reply(Model::DEFAULT, &StoryOptions::default(), &[])
            .await
            .unwrap();
        assert!(start.elapsed() >= MockProvider::DEFAULT_DELAY);
    }

    #[tokio::test(start_paused = true)]
    async fn fails_every_nth_call() {
        let mock = MockProvider::new(Duration::ZERO, NonZeroU32::new(3));
        for call in 1..=9 {
            assert_eq!(
                mock.reply(Model::DEFAULT, &StoryOptions::default(), &[])
                    .await
                    .is_err(),
                call % 3 == 0,
                "call {call}"
            );
        }

        let mock = MockProvider::new(Duration::ZERO, NonZeroU32::new(1));
        assert!(
            mock.story(Model::DEFAULT, &StoryOptions::default().into())
                .await
                .is_err()
        );
        assert!(
            mock.reply(Model::DEFAULT, &StoryOptions::default(), &[])
                .await
                .is_err()
        );
    }
}
