run choose-action "MENU_FROM=action" tap:368,96 wait:1.2 tap:250,147 wait:1.2 tap:368,96 wait:1.2 tap:250,252 wait:1.2 pic:submenu tap:250,294 wait:1
run slide-action-down "MENU_FROM=action MENU_ON=down" drag:0.7,0.4,0.3,368,96,250,147 wait:1.5 pic:end
run slide-native "MENU_FROM=native" drag:0.7,0.4,0.3,368,96,250,147 wait:1.5 pic:end
run slide-rows "MENU_FROM=rows" drag:1.2,0.4,0.3,150,320,250,405 wait:1.5 pic:end
run slide-hold "MENU_FROM=hold" drag:1.2,0.4,0.3,150,320,250,405 wait:1.5 pic:end
for from in kit rows hold; do
run pans-$from "MENU_FROM=$from" drag:0.02,0.25,0.3,150,600,150,450 wait:1.5 drag:0.3,0.25,0.3,150,600,150,450 wait:1.5 drag:0.02,0.3,1.0,150,320,210,322 wait:1.5 pic:short-swipe drag:0.3,0.3,0.05,150,320,210,322 wait:1.5 drag:0.02,0.3,0.05,150,320,300,322 wait:1.5 pic:after-swipe drag:0.7,0.3,0.3,150,320,150,500 wait:1.5 pic:after-hold-drag
done
