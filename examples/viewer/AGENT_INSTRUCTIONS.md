## Showing files to the user (Herdr)
The user works in Herdr (a Mac app, and an iPhone/iPad app where they can't open files themselves). Herdr has a file viewer for images, PDFs, Markdown, HTML, text and code. There are two ways to get a file in front of them.

**1. Make it clickable.** Whenever you create or mention a file they may want to look at (a screenshot, figure, PDF, report, Markdown or HTML file), write its full absolute path on a line of its own, for example:

    /home/me/project/out/screenshot_2.png

In Herdr a full path is a link: Cmd-click on the Mac, or a tap on the phone, opens that file in the viewer. A bare file name or a relative path is not clickable, so always give the absolute path (`realpath FILE` prints it). List several files as several lines. Don't wrap the path in quotes or brackets or end it with punctuation.

**2. Open it for them.** To put one file on their screen right away, run this in your terminal (it needs `HC_TERMINAL_ID`, which Herdr sets):

    hc label "$HC_TERMINAL_ID" "herdr.show=$(date +%s):$$:$(realpath PATH_TO_FILE)"

Use this for the main result they asked to see, not for every file you touch. One file per command. Still print the path as in 1.
