; One evening. A keeper and the pending take live only in powered WRAM.
.p816
.smart
.include "hw.inc"
.include "ppu_init.inc"
.segment "CODE"
LAST_PAD=$30
MAP=$0800
VENUE=$40
TAKE=$42
KEEPER=$44
HEARD=$46
ACTIVE=$48
SLEEPING=$4a
BOOK=$4c
EPOCH=$4e
STEP=$50
NOTE=$52
RUNS=$56
FRAME=$58
PAD=$5a
POSE=$5c
OLD_POSE=$5e
DIRTY=$60
BEGAN=$62
COMPLETED=$64
STRUM=$68
TRACE_N=$66
TRACE=$0600             ; last play: 12 pairs of elapsed frame and note ID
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
.ifdef COMPOSITION
    ldx #$84
.else
    ldx #STRUM
.endif
@clear:
    stz a:0,x
    dex
    dex
    bpl @clear
    ; A button held through power-on is not a press until it is released.
    lda #$ffff
    sta a:LAST_PAD
.ifdef COMPOSITION
    lda #255
    sta a:EDIT
.endif
    sep #$20
    .a8
    lda #$8f
    sta INIDISP
    ppu_quiet
    stz NMITIMEN
    stz HDMAEN
    stz TS
    jsr install_station_audio
    sta a:EPOCH
    lda #1
    sta BGMODE
    sta TM
    sta BG12NBA
    stz BG1SC
    stz BG1HOFS
    stz BG1HOFS
    lda #$ff
    sta BG1VOFS
    stz BG1VOFS
    jsr colors
    lda #28
    sta CGADD
    lda palette+24
    sta CGDATA
    lda palette+25
    sta CGDATA
    lda #$80
    sta VMAIN
    ldx #$1000
    stx VMADD
    lda #1
    sta a:$4300
    lda #$18
    sta a:$4301
    ldx #tiles
    stx a:$4302
    stz a:$4304
    ldx #17408
    stx a:$4305
    lda #1
    sta a:$420b
    ldx #0
    stx VMADD
    ldx #1024
@blank:
    stz VMDATAL
    stz VMDATAL+1
    dex
    bne @blank
    rep #$20
    .a16
    jsr room
    jsr begin
    jsr captions
    sep #$20
    .a8
    lda #1
    sta NMITIMEN
@frame:
    jsr pad_edge
    .a16
    sta a:PAD
    inc a:FRAME
    jsr listen
    lda a:PAD
    bit #$1000
    beq @awake
    lda a:SLEEPING
    eor #1
    sta a:SLEEPING
    sep #$20
    .a8
    jsr colors
    rep #$20
    .a16
    lda a:SLEEPING
    beq @wake
    lda #5
    jsr send
    stz a:ACTIVE
    stz a:POSE
    jmp @changed
@wake:
    jsr begin
    jmp @changed
@awake:
    lda a:SLEEPING
    beq :+
    jmp @paint
:
    lda a:PAD
    bit #$0040
    beq @choice
    lda a:BOOK
    eor #1
    sta a:BOOK
.ifdef COMPOSITION
    jmp @changed
.else
    bra @changed
.endif
@choice:
.ifdef COMPOSITION
    jsr cadence_input
    beq :+
    jmp @paint
:
.endif
    lda a:ACTIVE
    bne @paint
    lda a:PAD
    bit #$8000
    beq @keep
    lda a:VENUE
    beq @cull
    stz a:VENUE
    stz a:BOOK
    jsr room
    bra @changed
@cull:
    lda a:HEARD
    beq @paint
    lda a:TAKE
    eor #1
    sta a:TAKE
    stz a:KEEPER
.ifdef COMPOSITION
    lda #255
    sta a:EDIT
    stz a:PROPOSALS
.endif
    stz a:HEARD
    jsr begin
    bra @changed
@keep:
    ; After a take the choice waits for A or B. Nothing replays on its own.
    bit #$0080
    beq @paint
    lda a:VENUE
    bne @replay
    lda a:HEARD
    beq @paint
    lda a:KEEPER
    bne @show
    inc a:KEEPER
    bra @changed
@show:
    inc a:VENUE
    stz a:BOOK
    jsr room
@replay:
    jsr begin
    bra @changed
@changed:
    lda #1
    sta a:DIRTY
@paint:
    jsr hand
    lda a:DIRTY
    beq :+
    jsr captions
:
    jmp @frame
.endproc

.proc colors
    .a8
    stz CGADD
    ldx #0
    lda a:SLEEPING
    beq :+
    ldx #32
:
    ldy #32
@write:
    lda palette,x
    sta CGDATA
    inx
    dey
    bne @write
    rts
.endproc

.proc begin
    .a16
    lda a:EPOCH
    beq @failed
.ifdef COMPOSITION
    sep #$20
    .a8
    lda a:EDIT
    sta a:$2142
    rep #$20
    .a16
.endif
    lda a:VENUE
    asl
    inc a
    clc
    adc a:TAKE
    jsr send
    lda #1
    sta a:ACTIVE
    sta a:DIRTY
    lda #$ffff
    sta a:STEP
    stz a:POSE
    stz a:TRACE_N
    inc a:RUNS
    lda a:FRAME
    sta a:BEGAN
    rts
@failed:
    lda #1
    sta a:DIRTY
    rts
.endproc
.proc send
    .a16
    ldx a:EPOCH
    beq @done
    sep #$20
    .a8
    sta a:$2141
    lda a:EPOCH
    inc a
    bne :+
    inc a
:
    sta a:EPOCH
    sta a:$2140
    rep #$20
    .a16
@done:
    rts
.endproc
.proc listen
    .a16
    lda a:STRUM
    beq :+
    dec a:STRUM
    bne :+
    stz a:POSE
:

    lda a:ACTIVE
.ifdef COMPOSITION
    bne :+
    rts
:
.else
    beq @done
.endif
    sep #$20
    .a8
    lda a:$2140
    cmp a:EPOCH
    bne @leave
    lda a:$2142
    cmp #$ff
    bne @note
    lda a:STEP
    cmp #$ff               ; command acknowledged before its first timer tick
    beq @leave
    rep #$20
    .a16
    stz a:ACTIVE
    stz a:POSE
    lda #1
    sta a:DIRTY
    sta a:HEARD
    inc a:COMPLETED
    rts
@note:
    .a8
    cmp a:STEP
    beq @leave
    sta a:STEP
    lda a:$2143
    sta a:NOTE
    rep #$20
    .a16
    lda a:NOTE
    and #255
    beq :+
    ldx #4
    stx a:STRUM
    lda #1
:
    sta a:POSE
    lda a:TRACE_N
.ifdef COMPOSITION
    cmp #16
.else
    cmp #12
.endif
    bcs @done
    asl
    asl
    tax
    lda a:FRAME
    sec
    sbc a:BEGAN
    sta a:TRACE,x
    lda a:NOTE
    sta a:TRACE+2,x
.ifdef COMPOSITION
    cpx #12*4
    bne :+
    ldy a:EDIT
    cpy #255
    bne :+
    sta a:SOURCE_PITCH
:
.endif
    inc a:TRACE_N
    rts
@leave:
    rep #$20
    .a16
@done:
    rts
.endproc

; Both scenes share the tileset. Transfer the 19 scenery rows on a scene cut.
.proc room
    .a16
    sep #$20
    .a8
    lda #$80
    sta INIDISP
    ldx #0
    stx VMADD
    ldx #art_map
    lda a:VENUE
    beq :+
    ldx #art_map+1216
:
    stx a:$4302
    ldx #1216
    stx a:$4305
    lda #1
    sta a:$420b
    rep #$20
    .a16
    stz a:OLD_POSE
    rts
.endproc

; Each record is a map word address plus two tile IDs. Only the picking
; hand changes when the SPC reports a note or rest.
.proc hand
    .a16
    lda a:POSE
    cmp a:OLD_POSE
    beq @done
    sta a:OLD_POSE
    ldx #0
    lda a:VENUE
    beq @record
    ldx #96
@record:
    lda motion,x
    cmp #$ffff
    beq @done
    sta VMADD
    lda a:POSE
    beq @idle
    lda motion+4,x
    bra @write
@idle:
    lda motion+2,x
@write:
    sta VMDATAL
    txa
    clc
    adc #6
    tax
    bra @record
@done:
    rts
.endproc

.proc captions
    .a16
    stz a:DIRTY
    lda #20*32+2
    sta VMADD
    ldx #studio
    lda a:VENUE
    beq :+
    ldx #yard
:
    jsr line
    lda #22*32+2
    sta VMADD
    lda a:EPOCH
    beq @silent
    lda a:SLEEPING
    bne @sleep
    lda a:BOOK
    beq @status
.ifdef COMPOSITION
    lda a:ACTIVE
    beq @label
    lda a:PROPOSALS
    beq @label
    ldx #wrote_rest
    lda a:EDIT
    beq @write
    ldx #wrote_g
    cmp #4
    beq @write
    ldx #wrote_a
    bra @write
@label:
    ldx #model_name
    lda a:POLICY
    beq @write
    ldx #rule_name
    cmp #1
    beq @write
    ldx #hand_name
    bra @write
.endif
    ldx #rain
    lda a:TAKE
    beq @write
    ldx #hollow
    bra @write
@silent:
    ldx #no_sound
    bra @write
@sleep:
    ldx #sleep
    bra @write
@status:
    lda a:ACTIVE
    beq @complete
    ldx #listening
    lda a:VENUE
    beq @write
    ldx #family
    bra @write
@complete:
    lda a:VENUE
    bne @quiet
    lda a:KEEPER
    beq @heard
    ldx #kept
    bra @write
@heard:
    ldx #heard
    bra @write
@quiet:
    ldx #quiet
@write:
    jsr line
    lda #25*32+2
    sta VMADD
    lda a:SLEEPING
    bne @wake
    lda a:ACTIVE
    bne @playing
    lda a:VENUE
    bne @again
    lda a:KEEPER
    bne @show
.ifdef COMPOSITION
    ldx #edit_keys
    lda a:BOOK
    bne @end
.endif
    ldx #choose
    bra @end
@wake:
    ldx #wake
    bra @end
@playing:
    ldx #watch
    bra @end
@show:
    ldx #show
    bra @end
@again:
    ldx #again
@end:
    jsr line
    ; With the notebook open after a take, the second footer row keeps the
    ; way to finish in view. Every other screen leaves it blank.
    lda #26*32+2
    sta VMADD
    ldx #blank
.ifdef COMPOSITION
    lda a:SLEEPING
    ora a:ACTIVE
    ora a:VENUE
    ora a:KEEPER
    bne :+
    lda a:BOOK
    beq :+
    ldx #choose
:
.endif
    jsr line
    sep #$20
    .a8
    lda #15
    sta INIDISP
    rep #$20
    .a16
    rts
.endproc
.proc line
    .a16
    ldy #28
@char:
    lda a:0,x
    and #255
    beq @blank
    inx
    cmp #32
    bne :+
    lda #64
:
    sec
    sbc #64
    ora #$0400     ; text has its own cream ink while the room is dark
    sta VMDATAL
    dey
    bne @char
    rts
@blank:
    lda #0
@pad:
    sta VMDATAL
    dey
    bne @pad
    rts
.endproc
.ifdef COMPOSITION
.include "cadence.inc"
.endif
.include "pad_map.inc"
.include "station_audio.inc"
studio: .asciiz "A GOOD MEASURE   HOME STUDIO"
yard: .asciiz "A GOOD MEASURE   BACK YARD"
listening: .asciiz "GUITAR RIFF   BASS ANSWERS"
family: .asciiz "THE FIRST ROW IS FAMILY"
heard: .asciiz "LET THE LAST NOTE SETTLE"
kept: .asciiz "ONE KEEPER FOR TONIGHT"
quiet: .asciiz "A LITTLE QUIET AFTER THE SET"
rain: .asciiz "NOTEBOOK   RAIN ON TIN"
hollow: .asciiz "NOTEBOOK   HOLLOW OAK"
sleep: .asciiz "THE ROOM IS RESTING"
wake: .asciiz "START WAKE"
choose: .asciiz "A KEEP   B TRY ANOTHER"
watch: .asciiz "X NOTEBOOK   START REST"
show: .asciiz "A PLAY THE YARD   B CULL"
again: .asciiz "A PLAY AGAIN   B GO HOME"
no_sound: .asciiz "SOUND UNIT DID NOT ANSWER"
blank: .byte 0
rti_stub: rti
.byte "TOKENS4SNES-MEASURE",0
palette: .res 64
art_map: .res 2432
motion: .res 192
tiles: .res 17408
.segment "HEADER"
.byte "A GOOD MEASURE       "
.byte $20,0,5,0,1,0,0
.word 0,0
.segment "VECTORS"
.word 0,0,rti_stub,rti_stub,rti_stub,rti_stub,0,rti_stub
.word 0,0,rti_stub,0,rti_stub,rti_stub,reset,rti_stub
