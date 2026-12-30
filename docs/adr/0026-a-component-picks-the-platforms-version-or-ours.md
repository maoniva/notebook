# A component picks the platform's version or ours

A component that a platform also has is written as an **adaptive component**, the one screens use, over a **drawn
version**, which is ours, and a **platform version** for each platform whose own we use. The platform version shows
where the host can show it and the app wants it there, and the drawn version everywhere else. The owner decided this
on 29 December 2026 (#1074). The first is the segmented control, which will be iOS's own in the settings and ours on
the Mac and Linux. `docs/design/native-views.md` has the design, and nothing of it is built yet.

- **Why.** Menus, dialogs, the day picker, the sheet and the paste control each came to the platform by a way of their
  own. For some the component picks, and for others the screen does. Each new one would add another way.
- **The app chooses, not the host.** Whether a platform's version suits Notebook is a matter of how the app should look,
  so a host says only what it can show. The adaptive component holds a default for each platform, and a use may say
  otherwise.

## What this changes

- **ADR 0006** says that shared code never asks which platform it runs on. A default for each platform needs the name.
  This is the listed exception that record allows: the host names its platform, and only the kit's one picking function
  reads it, which a check holds to. Everything else goes on asking what a host provides.
- **ADR 0024** says the controls inside the iPhone's sheet stay the kit's, so that they are the same as on the Mac, and
  sets native ones aside because "the settings would be built twice". With an adaptive component they are built once.
  A control in the settings may now be the platform's, and the iPhone's settings then look a little unlike the Mac's,
  which the owner accepts.
- **ADR 0023 stands.** Drawing over a platform view goes onto a surface of its own, but no picture is kept from one
  frame to compose into the next.

## Considered options

- **The host chooses**, by saying it lacks a view the app does not want. The host would then hold a decision about
  Notebook's look, and one screen could not differ from another.
- **Each screen chooses**, as it does today for the day picker and the sheet. Every screen would repeat the choice.
- **One drawn look everywhere**, as ADR 0009 chose. It is the least work, and it is what the owner moved away from in
  ADR 0024.

## Consequences

- A component with a platform version has two looks to keep up, and a script can check only that the platform's was
  picked, where it lies and what choosing does.
- Every component with a platform version keeps its drawn one, for Linux, for the test host and for opting out.
- The kit and the hosts are to serve another app later, which may use the platform's navigation. Only the sheet holds
  our drawing in a container of the platform's now, and what is built must leave room for several at once.
