# Third-party notices for wirdrop-menu

## WinUI (microsoft-ui-xaml)

The menus and the one-line text box are drawn by this crate, not by WinUI, but they look and behave
like WinUI 3's: the sizes, margins, corner radii, colours, shadows, animation curves and the rules
for opening and closing submenus (`src/style.rs`, `src/layout.rs`, `src/placement.rs`,
`src/acrylic.rs`, `src/window.rs`, `src/field.rs`) are taken from WinUI's source,
https://github.com/microsoft/microsoft-ui-xaml, tag `winui3/release/2.7.2`, under this license:

MIT License

Copyright (c) Microsoft Corporation. All rights reserved.

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE
