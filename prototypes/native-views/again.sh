at="CONTROL_AT=130,103,252,34 SLIDER=27,781,348,35 FIX=1"
open="maybe:Continue timeddrag:0.02,0.15,0,330,128,30,128 wait:1.5 tap:315,803 wait:2.2"
sideways="tap:250,660 wait:0.8 timeddrag:0.05,0.4,0.3,290,660,170,640 wait:0.8 pic:left timeddrag:0.05,0.5,0.1,170,660,290,660,290,780 wait:0.8 timeddrag:0.05,0.5,0.1,290,660,350,660,350,560 wait:0.8 pic:right"
closes="timeddrag:0.05,0.3,0.3,250,660,250,560 wait:2.5 timeddrag:0.05,0.3,0.3,60,600,60,800 wait:2.5 pic:back timeddrag:0.05,0.3,0,250,660,250,868 wait:1.2"
for how in host:off:app contest:on:contest; do IFS=: read n c r <<< "$how"
run again-$n "$at CONTEST=$c RULES=$r" $open $sideways $closes
done
