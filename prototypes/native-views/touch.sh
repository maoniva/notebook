at="CONTROL_AT=130,103,252,34 SLIDER=27,781,348,35 FIX=1"
open="maybe:Continue timeddrag:0.02,0.15,0,330,128,30,128 wait:1.5 tap:315,803 wait:2.2"
sideways="timeddrag:0.05,0.4,0.3,170,660,290,660 wait:0.8 timeddrag:0.05,0.4,0.2,290,660,170,640 wait:0.8 timeddrag:0.05,0.5,0.1,170,660,290,660,290,780 wait:0.8"
upanddown="timeddrag:0.05,0.3,0.3,250,660,250,560 wait:1 pic:scrolled timeddrag:0.05,0.3,0.3,60,600,60,680 wait:1"
slider="timeddrag:0.05,0.6,0.1,100,798,250,798,250,862 wait:1"
closes="timeddrag:0.05,0.3,0,250,660,250,868 wait:1.2"
for how in host:off:app uikit:off:contest contest:on:contest; do IFS=: read n c r <<< "$how"
run fix-$n "$at CONTEST=$c RULES=$r" $open tap:250,660 wait:0.6 $sideways $upanddown
run slide-$n "$at CONTEST=$c RULES=$r" $open $slider pic:slid $closes
done
