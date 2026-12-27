run kit "MENU_FROM=kit" tap:368,96 wait:1.5 pic:open tap:100,600 wait:1
run action "MENU_FROM=action" tap:368,96 wait:1.5 pic:open labels tap:100,600 wait:1 pic:closed
run action-down "MENU_FROM=action MENU_ON=down" hold:368,96,0.6 wait:1.5 pic:open tap:100,600 wait:1
run native "MENU_FROM=native" tap:368,96 wait:1.5 pic:open tap:100,600 wait:1
