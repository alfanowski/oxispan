# Specification

What Oxispan is, precise enough to write a renderer from.

| Document | Answers |
| --- | --- |
| [Vocabulary](vocabulary.md) | What can a page be made of, and what does each word become? |
| [Catalogue](../catalog/README.md) | Which native components are covered, and which are left? |
| [Protocol](protocol.md) | What crosses between the core and a renderer, and in what order? |
| [State and threads](state-and-threads.md) | Who runs where, and who owns what? |
| [System](system.md) | How does an app ask the system, and who owns the files it answers with? |
| [Custom components](custom-components.md) | What if the system has no such component? |

Each document says what is **implemented** and what is only **designed**. Where the
code and a document disagree on something implemented, that is a bug: report it.

The reasons are kept apart, in the [decision records](../decisions/README.md).
