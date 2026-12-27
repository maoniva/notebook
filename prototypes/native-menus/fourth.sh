films=""
for i in 1 2 3 4 5 6; do films="$films hold:368,96,0.3 wait:1.5 tap:100,600 wait:1.2"; done
run film-kit "MENU_FROM=kit" film $films
run film-action "MENU_FROM=action" film $films
run film-native "MENU_FROM=native" film $films
for from in kit rows hold; do
run pans-$from "MENU_FROM=$from" drag:0.3,0.25,0.3,150,600,150,450 wait:4 pic:after-held-pan drag:0.02,0.3,1.0,150,320,210,322 wait:1.5 drag:0.02,0.3,0.05,150,320,300,322 wait:1.5 pic:after-swipe tap:212,482 wait:1.5 drag:0.8,0.3,0.3,150,320,150,500 wait:1.5 pic:after-hold-drag
done
run hold-place "MENU_FROM=hold" hold:150,320,0.9 wait:1.5 pic:open
run film-image "MENU_FROM=action MENU_IMAGE=1" film hold:368,96,0.3 wait:1.5 tap:100,600 wait:1 hold:368,96,0.3 wait:1.5 tap:100,600 wait:1
run film-rows "MENU_FROM=rows" film hold:150,320,1 wait:1.5 tap:30,820 wait:1
run film-hold "MENU_FROM=hold" film hold:150,320,1 wait:1.5 tap:30,820 wait:1
