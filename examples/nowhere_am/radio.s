; A counted small-hours broadcast. The SPC timer owns the notes.
.p816
.smart
.include "hw.inc"
LAST_PAD=$30
MAP=$0800
EDITION=$40
PHASE=$42
LEFT=$44
REEL=$46
MUTED=$48
BOOK=$4a
PAGE=$4c
FILED=$4e
FRAME=$50
PAD=$52
EPOCH=$54
DIRTY=$56
TOWN=$58
STATION=$5a
TOPIC=$5c
SOURCE=$5e
LAST_STEP=$60
LAST_NOTE=$62
AUDIO_READY=$64
.segment "CODE"
.proc reset
    sei
    clc
    xce
    cld
    rep #$30
    .a16
    .i16
    ldx #$01ff
    txs
    phk
    plb
    lda #0
    tcd
    ldx #$94
@clear:
    stz a:0,x
    dex
    dex
    bpl @clear
    sep #$20
    .a8
    lda #$8f
    sta INIDISP
    stz NMITIMEN
    stz HDMAEN
    stz MOSAIC
    stz SETINI
    stz CGWSEL
    stz CGADSUB
    stz TS
    jsr install_station_audio
    sta a:EPOCH
    sta a:AUDIO_READY
    lda #1
    sta BGMODE
    sta TM
    sta BG12NBA
    stz BG1SC
    stz BG1HOFS
    stz BG1HOFS
    lda #255
    sta BG1VOFS
    stz BG1VOFS
    stz CGADD
    ldx #0
@colors:
    lda palette,x
    sta CGDATA
    inx
    cpx #32
    bne @colors
    lda #$80
    sta VMAIN
    ldx #$1000
    stx VMADD
    ldx #tiles
    ldy #16384
    jsr upload
    ldx #0
    stx VMADD
    ldx #art_map
    ldy #2048
    jsr upload
    rep #$20
    .a16
    jsr load_log
    jsr tune
    jsr flush
    sep #$20
    .a8
    lda #1
    sta NMITIMEN
    lda #15
    sta INIDISP
@frame:
    jsr pad_edge
    .a16
    sta a:PAD
    inc a:FRAME
    jsr flush
    lda a:$2142
    and #255
    sta a:LAST_STEP
    lda a:$2143
    and #255
    sta a:LAST_NOTE
    lda a:PAD
    bit #$2000
    beq @dial
    stz a:EDITION
    jmp @retune
@dial:
    bit #$0200
    beq @higher
    lda a:EDITION
    sec
    sbc #17
    bra @set
@higher:
    bit #$0100
    beq @mute
    lda a:EDITION
    clc
    adc #17
@set:
    and #127
    sta a:EDITION
@retune:
    jsr tune
    jmp @frame
@mute:
    bit #$0c00
    beq @log
    lda a:MUTED
    eor #1
    sta a:MUTED
    jsr score
    jmp @paint
@log:
    bit #$0040
    beq @book
    lda a:BOOK
    eor #1
    sta a:BOOK
    stz a:PAGE
    jsr score
    jmp @paint
@book:
    lda a:BOOK
    beq @air
    lda a:PAD
    bit #$0080
    beq @recall
    inc a:PAGE
    sep #$20
    .a8
    lda a:PAGE
    cmp a:COUNT
    rep #$20
    .a16
    bcc @paint
    stz a:PAGE
    bra @paint
@recall:
    bit #$1000
    beq @again
    lda a:COUNT
    and #255
    beq @again
    lda a:PAGE
    asl
    tax
    lda a:ENTRIES,x
    and #127
    sta a:EDITION
    jsr tune
    lda a:ENTRIES+1,x
    and #1
    sta a:REEL
    bra @paint
@air:
    lda a:PAD
    bit #$4000
    beq @file
    lda a:PHASE
    cmp #3
    bcs @again
    lda a:REEL
    eor #1
    sta a:REEL
    bra @paint
@file:
    bit #$1000
    beq @repeat
    lda a:PHASE
    cmp #4
    bne @again
    lda a:FILED
    bne @again
    jsr append
    inc a:FILED
    bra @paint
@repeat:
    bit #$0010
    beq @skip
    jsr begin_beat
    bra @paint
@skip:
    bit #$0080
    bne @next
    lda a:PHASE
    cmp #4
    beq @again
    dec a:LEFT
    bne @again
@next:
    inc a:PHASE
    lda a:PHASE
    cmp #5
    bcc :+
    stz a:PHASE
    stz a:FILED
:
    jsr begin_beat
@paint:
    jsr captions
@again:
    jmp @frame
.endproc
.proc tune
    .a16
    lda a:EDITION
    and #3
    asl
    sta a:TOWN
    lda a:EDITION
    lsr
    lsr
    and #3
    asl
    sta a:STATION
    lda a:EDITION
    lsr
    lsr
    lsr
    lsr
    and #3
    asl
    sta a:TOPIC
    stz a:BOOK
    stz a:PAGE
    stz a:FILED
    stz a:PHASE
    stz a:REEL
    jsr begin_beat
    jmp captions
.endproc
.proc begin_beat
    .a16
    lda a:PHASE
    asl
    tax
    lda lengths,x
    sta a:LEFT
.endproc
.proc score
    .a16
    lda a:BOOK
    ora a:MUTED
    bne @stop
    lda a:PHASE
    beq @send
    cmp #3
    beq @send
    bcs @stop
    lda a:EDITION
    and #64
    beq :+
    lda #2
    bra @send
:
    lda #1
    bra @send
@stop:
    lda #5
@send:
    sep #$20
    .a8
    sta a:$2141
    inc a:EPOCH
    lda a:EPOCH
    sta a:$2140
    rep #$20
    .a16
    rts
.endproc
lengths: .word 100,180,166,94,0
.include "show.inc"
.include "log.inc"
.include "pad_map.inc"
.include "station_audio.inc"
rti_stub: rti
.byte "NOWHERE-AM-DIAL",0
palette: .res 32
art_map: .res 2048
tiles: .res 16384
.segment "HEADER"
.byte "SUPER NOWHERE AM     "
.byte $20,2,5,1,1,0,0
.word 0,0
.segment "VECTORS"
.word 0,0,rti_stub,rti_stub,rti_stub,rti_stub,0,rti_stub
.word 0,0,rti_stub,0,rti_stub,rti_stub,reset,rti_stub
