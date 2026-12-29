- next to the crop button there should be 4 input boxes (left,right,top,bottom)
- the padding should be in sync with these values as well.
- also right now crop and resize dont work together. in my opinion crop happens after resize. so you resize, then crop happens.
it looks like its reversed / not uniform right now. 

- the reset factory modal is very tall. make that better and smaller.

- main window UI should be gray not some blue tint. (the buttons, ... that have a color are fine. im talking about the transparent grid and the toolbar, ... they are kinda blue, use a grayscale bg color (adjustable by me easily so put these in a theme.rs file or something. and try to reuse the same colors.))

remove the borders or embosses or whatever they are called around the toolbar (specially under it) and above the status bar 