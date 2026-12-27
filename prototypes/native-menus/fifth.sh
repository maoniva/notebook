downs="" films=""
for i in 1 2 3 4 5 6; do downs="$downs tap:368,96 wait:1.6 tap:100,600 wait:1.6"; films="$films hold:368,96,0.3 wait:1.5 tap:100,600 wait:1.2"; done
run t-action-down "MENU_FROM=action MENU_ON=down" $downs
run t-action-again "MENU_FROM=action" $downs
run t-kit-again "MENU_FROM=kit" $downs
run slide-action-down "MENU_FROM=action MENU_ON=down" drag:0.7,0.4,0.3,368,96,250,147 wait:1.5 pic:end
for from in kit rows hold; do
run slow-swipe-$from "MENU_FROM=$from" drag:0.3,0.3,1.0,150,320,300,322 wait:1.5 pic:end
done
