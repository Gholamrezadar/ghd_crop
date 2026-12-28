app.rs is very long
i prefer a folder called src/app and src/cli
cli is pretty small so keep it one file
but app is very large. break it into small meaningful files

also main.rs : at the top you check if you need to run it in cli mode and run  cli::run which i like a lot

but you dont do something similar for app mode

i prefer to have app::run or something there so main remains very small.

also in terms of adding comments you are lacking. add comments at the top of evry function (small comment, what it is and special notes if needed)

also in the UI code you forgot to add comments that say what these few lines are. some are extracted into functinos which is good but where we have lots of ui code (text, button, ... mark what these are)

default zoom (also the 0 button) should leave a small gap (4px or so and not fully fit the image (because it makes it hard to later see the handles for crop. ))

handles for crop (the lines are still white. make them transparent black (70%))

remove ghd_crop title from the toolbar. 

reduce the height of the toolbar (75% of current)

also reduce the height of status bar (80% of current) 

make sure icons and text , ... are scaled accordingly to fit in the new toolbar and 

new feature: pressing space full screens the image at 100% if smaller than screen and fit to screen if more

new feature: in the crop mode add rule of thirds lines (transparent black (30%))
