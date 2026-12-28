# How it works

Architecture and the moment-by-moment flows behind dictation and meetings.

* [Architecture](architecture.md) - The pieces of Kaapi, what each one owns, and how they talk to each other.
* [Dictation flow](dictation-flow.md) - What happens from the moment you press the shortcut to the moment text appears, including every failure path.
* [Speech engine](speech-engine.md) - How Kaapi turns 16 kHz audio into Indian-script text with tinyasr, and how model packs are found and loaded.
* [Paste and clipboard](paste-and-clipboard.md) - How Kaapi types into other apps by borrowing the clipboard for a moment, per platform.
* [Meetings pipeline](meetings-pipeline.md) - How two live audio tracks become a timed, saved transcript, per platform, with the threading and failure behaviour.
