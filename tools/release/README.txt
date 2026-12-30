prodigee, a whole studio in one rack. https://prodigee.qtx.es

To try it:       ./bin/prodigee
To install it:   cp -r bin share ~/.local/
                 (and ~/.local/bin has to be in your PATH)
To remove it:    rm -r ~/.local/bin/prodigee ~/.local/share/prodigee
                 rm ~/.local/share/applications/prodigee.desktop
                 rm ~/.local/share/icons/hicolor/scalable/apps/prodigee.svg

It needs a 64-bit PC with glibc 2.35 or later (Ubuntu 22.04, Debian 12, Fedora 36, or
newer), ALSA (libasound.so.2), and a graphics card with Vulkan or OpenGL.

MIT or Apache-2.0. The recordings and the voices have their own licenses, all free, and some
ask to be named: share/prodigee/library/CREDITS.md, and those of guitars/ and voices/ there.
