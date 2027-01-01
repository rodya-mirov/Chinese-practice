# Saved formats

What the app has saved, in every format it ever had. The tests read each sample, and check that the app still writes exactly the newest one. The databases are created from the migrations here.

**The other files here are only ever added, never edited, renamed or removed.** CI checks every commit of a pull request for that. People have files in these formats, so a format can't be corrected afterwards. If a test fails because of a sample, change the code, not the sample.

A format is fixed as soon as any build has saved real data with it, **merged or not**. If a new sample or migration has never been used with real data, it can still be corrected by amending the commit that added it.

## Changing a format

1. **Never rename a saved field or stored name, and never change what it means or its shape.** Add a new one instead.
2. **Give the format a new number.** For chats that is `FORMAT` in `history.rs`, and for the story ideas in `ideas.rs`. For a database it is a new migration at the end of `MIGRATIONS`. The story options have none, and each field that can't be read has its default.
3. **Convert the old one when it is read**, if the new field replaces something. The old field stays readable for good.
4. **Add a sample with every field and every stored name filled in**, and a test that reads it. Point the test that checks what is written at the new sample. The old samples and the tests that read them stay.
