#!/bin/sh
# Made-up cards and dog tags for testing ID reading. Names start with TEST, numbers are not real.
# sh tests/ai/ids.sh <folder>
set -e; D=$1; mkdir -p "$D"; : > "$D/truth.tsv"
S=/usr/share/fonts/liberation-sans-fonts/LiberationSans-Regular.ttf; B=/usr/share/fonts/liberation-sans-fonts/LiberationSans-Bold.ttf; M=/usr/share/fonts/google-noto/NotoSansMono-CondensedMedium.ttf
# name | last | first | number | blood | lines | angle | blur | ink | metal
tag() { magick -size 1000x580 xc:"#4d4a42" -fill "${10}" -draw "roundrectangle 10,10 990,570 130,130" -font "$M" -pointsize 78 -kerning 5 -fill "$9" -stroke none -gravity northwest -interline-spacing 4 -annotate +90+60 "$(printf "$6")" -attenuate .35 +noise Gaussian -rotate "$7" -bordercolor '#4d4a42' -border 60 -blur 0x"$8" -resize 1400x -quality 82 "$D/$1.jpg"; printf '%s\t%s\t%s\t%s\t%s\t%s\n' "$1" "$2" "$3" "$4" "$5" "$(printf "$6" | tr '\n' '|')" >> "$D/truth.tsv"; }
tag tag1 TEST-ADAMS JORDAN 9999900001 O+ 'TEST-ADAMS\nJORDAN R\n9999900001\nO POS\nNO PREFERENCE' 3 1 '#5b5c5e' '#b9babc'
tag tag2 TEST-BROWN CASEY 9999900002 A- 'TEST-BROWN\nCASEY L\n9999900002\nA NEG\nCATHOLIC' -6 2 '#707174' '#b4b5b8'
tag tag3 TEST-CRUZ ALEX 0103 B+ 'TEST-CRUZ ALEX M\n000 00 0103\nB POS\nBAPTIST' 2 1 '#66676a' '#c2c3c5'
tag tag4 TEST-DIAZ MORGAN 9999900004 AB+ 'TEST-DIAZ\nMORGAN\n9999900004 USMC\nAB POS\nPAGAN' -2 2.5 '#7b7c7f' '#b0b1b4'
tag tag5 TEST-EVANS RILEY 9999900005 O- 'TEST-EVANS, RILEY J\n9999900005\nO NEG\nLUTHERAN' 8 1 '#4b4c4e' '#a9aaad'
tag tag6 TEST-FORD TAYLOR 9999900006 A+ 'TEST-FORD\nTAYLOR Q\n9999900006\nA POS\nNKDA\nJEDI' 0 2 '#85868a' '#b6b7ba'
tag tag7 TEST-GRAY SAM 9999900007 '' 'TEST-GRAY\nSAM\nDOD ID 9999900007\nALLERGY PENICILLIN' 4 1.5 '#5f6063' '#bcbdbf'
tag tag8 TEST-HALL JAMIE 0108 O+ 'TEST-HALL\nJAMIE T\n000-00-0108\nO POS\nMETHODIST' -10 2 '#6d6e71' '#b2b3b6'
card() { magick -size 1000x630 gradient:"${10}"-white -font "$B" -fill '#223' -pointsize 34 -gravity northwest -annotate +40+26 'TRAINING SAMPLE - NOT A REAL CARD' -font "$S" -pointsize 44 -fill "$9" -interline-spacing 12 -annotate +330+110 "$(printf "$6")" -fill '#99a' -draw 'rectangle 40,110 290,430' -rotate "$7" -bordercolor '#54504a' -border 50 -blur 0x"$8" -resize 1400x -quality 82 "$D/$1.jpg"; printf '%s\t%s\t%s\t%s\t%s\t%s\n' "$1" "$2" "$3" "$4" "$5" "$(printf "$6" | tr '\n' '|')" >> "$D/truth.tsv"; }
card card1 TEST-IRWIN DREW 9999900011 A+ 'Name\nTEST-IRWIN, DREW K\nRank\nSGT\nDoD ID Number\n9999900011\nBlood Type\nA+' 2 1 '#222' '#d8e2ee'
card card2 TEST-JONES AVERY 9999900012 '' 'TEST-JONES\nAVERY\nPay grade E5\nArmy\nDoD ID 9999900012\nExpires 2028JAN01' -4 2 '#333' '#e6e0d2'
card card3 TEST-KIM QUINN 9999900013 B- 'Surname: TEST-KIM\nGiven name: QUINN\nService: Marine Corps\nID no. 9999900013\nBlood: B NEG\nSex: F' 5 1.5 '#444' '#d6e8dc'
card card4 TEST-LOPEZ ROWAN 9999900014 O+ 'ROWAN A. TEST-LOPEZ\nStaff Sergeant\nUS Air Force\nDoD ID 9999900014\nBlood type O POS' 0 2 '#333' '#e8d9d9'
card card5 TEST-MOORE SKYLER 9999900015 AB- 'LAST TEST-MOORE\nFIRST SKYLER\nMI P\nEDIPI 9999900015\nBLOOD AB NEG\nALLERGIES: SULFA' -3 1 '#222' '#dcdcf0'
card card6 TEST-NGUYEN KAI 9999900016 '' 'NATO ID CARD\nName TEST-NGUYEN\nForename KAI\nRank OF-2\nNumber 9999900016' 9 2 '#333' '#d8eef0'
