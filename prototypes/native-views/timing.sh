flicks=""; for i in 1 2 3 4; do flicks="$flicks timeddrag:0.03,0.25,0.3,200,620,200,470 wait:2.4 timeddrag:0.03,0.4,0.3,200,480,200,540 wait:2.4"; done
for i in 1 2 3; do for how in off on; do run timing-$how-$i "CONTEST=$how CLAIM=8" maybe:Continue $flicks; done; done
