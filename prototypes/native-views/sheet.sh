at="CONTROL_AT=130,103,252,34 SLIDER=27,781,348,35"
open="maybe:Continue timeddrag:0.02,0.15,0,330,128,30,128 wait:1.5 tap:315,803 wait:2.2"
touch="tap:250,660 wait:0.8 timeddrag:0.05,0.4,0.3,290,660,170,660 wait:0.8 timeddrag:0.05,0.4,0.2,170,660,300,630 wait:0.8 timeddrag:0.05,0.5,0.1,300,660,180,660,180,790 wait:0.8 pic:chosen timeddrag:0.05,0.3,0.3,250,660,250,560 wait:1 pic:scrolled timeddrag:0.05,0.3,0.3,60,600,60,760 wait:1 timeddrag:0.05,0.6,0.1,100,798,250,798,250,862 wait:1 timeddrag:0.05,0.3,0,250,660,250,868 wait:1.5"
run touch-host "$at CONTEST=off RULES=app" $open $touch
run touch-uikit "$at CONTEST=off RULES=contest" $open $touch
run touch-contest "$at CONTEST=on RULES=contest" $open $touch
