; Original orbital chart. The three-wave score and controller belong to the CPU.
.p816
.smart
.include "hw.inc"
.include "ppu_init.inc"
LAST_PAD = $30
MAP = $0800
PHASE = $40             ; 0 survey, 1 flying, 2 filed
WAVE = $42
LANE = $44
COLUMN = $46
TICK = $48
SAVES = $4a
SHIFTS = $4c
FRAMES = $4e
EDGES = $50
ROW = $52
EPOCH = $54
PAD = $56
HITS = $58              ; wave bit mask
SCANS = $5a
ZOOM = $5c
STATUS = $5e
BEEP = $62
MISSES = $60
.segment "CODE"

.ifdef COMET_GAME
    jmp reset
    jmp comet_done
    jmp comet_cancel
    jmp live_choose
.endif

.proc reset
    sei
    clc
    xce
    cld
    rep #$30
    .i16
    .a16
    ldx #$01ff
    txs
    lda #0
    tcd
    phk
    plb
    ldx #$62
@clear:
    stz a:0,x
    dex
    dex
    bpl @clear
    ; A button held through power-on is not a press until it is released.
    lda #$ffff
    sta a:LAST_PAD
    sep #$20
    .a8
    lda #$8f
    sta INIDISP
    ppu_quiet
    stz NMITIMEN
    stz HDMAEN
    jsr install_station_audio
    sta a:EPOCH
    lda #7
    sta BGMODE
    lda #1
    sta TM
    stz TS
    stz M7SEL
    stz BG1HOFS
    stz BG1HOFS
    lda #$ff
    sta BG1VOFS
    sta BG1VOFS
    stz M7B
    stz M7B
    stz M7C
    stz M7C
    lda #128
    sta M7X
    stz M7X
    lda #112
    sta M7Y
    stz M7Y
    jsr normal_scale
    stz CGADD
    ldx #0
@palette:
    lda palette,x
    sta CGDATA
    inx
    cpx #32
    bne @palette
    ; Mode 7 fetches the map from low VRAM bytes and chunky tiles from high bytes.
    lda #$80
    sta VMAIN
    ldx #0
    stx VMADD
@tiles:
    lda tiles,x
    sta VMDATAL+1
    inx
    cpx #8192
    bne @tiles
    stz VMAIN
    rep #$20
    .a16
    ldx #0
    ldy #0
@row:
    sty VMADD
    sep #$20
    .a8
@cell:
    lda chart,x
    sta VMDATAL
    inx
    txa
    and #31
    bne @cell
    rep #$20
    .a16
    tya
    clc
    adc #128
    tay
    cpx #896
    bne @row
    .ifdef COMET_GAME
    jsr setup_radio
    .endif
    jsr paint
    sep #$20
    .a8
    lda #1
    sta NMITIMEN
    lda #15
    sta INIDISP
@loop:
    jsr pad_edge
    .a16
    sta a:PAD
    inc a:SCANS
    lda a:BEEP
    beq :+
    dec a:BEEP
    bne :+
    lda #0
    jsr tone
:

    lda a:PHASE
    cmp #1
.ifdef COMET_GAME
    bne :+
    jmp @flight
:
.else
    beq @flight
.endif
    lda a:LAST_PAD
    and #$4000
    cmp a:ZOOM
    beq @launch
    sta a:ZOOM
    sep #$20
    .a8
    lda a:ZOOM+1
    beq @normal
    jsr survey_scale
    bra @scaled
@normal:
    jsr normal_scale
@scaled:
    rep #$20
    .a16
@launch:
.ifdef COMET_GAME
    lda a:PHASE
    cmp #2
    bne :+
    lda a:PAD
    bit #$0040            ; X requests a sign-off after the full flight log exists
    beq :+
    jsr comet_request
    jmp @loop
:
.endif
    lda a:PAD
    bit #$0080
    beq @loop
    inc a:SHIFTS
.ifdef COMET_GAME
    lda #0
    sta f:LIVE_FINISHED
    sta f:LIVE_IDS
    sta f:LIVE_IDS+2
.endif
    lda #25*128+2
    sta VMADD
    ldx #controls
    jsr chart_line
    stz a:WAVE
    stz a:LANE
    stz a:COLUMN
    stz a:TICK
    stz a:SAVES
    stz a:FRAMES
    stz a:EDGES
    stz a:HITS
    stz a:ZOOM
    stz a:MISSES
    lda #1
    sta a:PHASE
    sta a:STATUS
    sep #$20
    .a8
    jsr normal_scale
    rep #$20
    .a16
    jsr paint
    jmp @loop
@flight:
    inc a:FRAMES
    lda a:PAD
    and #$0c80
    beq @move
    inc a:EDGES
    lda a:PAD
    and #$0c00
    cmp #$0800
    bne @down
    lda a:LANE
    beq @fire
    dec a:LANE
    bra @fire
@down:
    cmp #$0400
    bne @fire
    lda a:LANE
    cmp #2
    beq @fire
    inc a:LANE
@fire:
    lda a:PAD
    bit #$0080
    beq @move
    lda a:WAVE
    cmp a:LANE
    bne @wrong
    lda a:COLUMN
    cmp #14
    bcc @early
    lda #2
    jsr blip
    inc a:SAVES
    ldx a:WAVE
    lda masks,x        ; byte below masks is masked away
    and #255
    ora a:HITS
    sta a:HITS
    lda #4
    sta a:STATUS
    bra @next
@wrong:
    lda #3
    bra @feedback
@early:
    lda #2
@feedback:
    sta a:STATUS
    jsr message
@move:
    inc a:TICK
    lda a:TICK
    cmp #3
    bcc @traffic
    stz a:TICK
    inc a:COLUMN
    lda a:COLUMN
    cmp #14
    bne :+
    lda #1
    jsr blip
    bra @traffic
:
    cmp #22
    bcc @traffic
    inc a:MISSES
    lda #5
    sta a:STATUS
@next:
    inc a:WAVE
    stz a:COLUMN
    stz a:TICK
    lda a:WAVE
    cmp #3
    bcc @signal
    lda #2
    sta a:PHASE
    lda a:SAVES
    clc
    adc #6
    sta a:STATUS
@signal:
    jsr paint
    lda a:PHASE
    cmp #2
    bne :+
    ; The results card replaces the steering legend with what works now.
    jsr result_hint
:
    jmp @loop
@traffic:
    jsr traffic
    jmp @loop
.endproc

.proc normal_scale
    .a8
    stz HDMAEN
    stz M7A
    lda #1
    sta M7A
    stz M7D
    sta M7D
    lda #128
    sta M7X
    stz M7X
    rts
.endproc

; Hold Y to magnify only the lanes. HDMA keeps the heading rows above line
; 48 and the status and legend rows from line 176 at full size. With unit
; scale the centre has no effect, so moving it to x 16 only anchors the
; magnified band at the left margin, where the lane names stay readable.
.proc survey_scale
    .a8
    lda #16
    sta M7X
    stz M7X
    lda #2
    sta a:$4310
    sta a:$4320
    lda #<M7A
    sta a:$4311
    lda #<M7D
    sta a:$4321
    ldx #survey_bands
    stx a:$4312
    stx a:$4322
    phk
    pla
    sta a:$4314
    sta a:$4324
    lda #6
    sta HDMAEN
    rts
survey_bands:
    .byte 48
    .word $0100
    .byte 64
    .word $00c0
    .byte 64
    .word $00c0
    .byte 1
    .word $0100
    .byte 0
.endproc

; Y is free here. X is a zero-terminated caption written from VMADD.
.proc chart_line
    .a16
    sep #$20
    .a8
    ldy #28
@print:
    lda a:0,x
    beq @blank
    inx
    cmp #32
    bne :+
    lda #64
:
    sec
    sbc #64
    sta VMDATAL
    dey
    bne @print
    bra @done
@blank:
    stz VMDATAL
    dey
    bne @blank
@done:
    rep #$20
    .a16
    rts
.endproc

.proc result_hint
    .a16
    lda #25*128+2
    sta VMADD
.ifdef COMET_GAME
    ; X is printed together with the flight result, where it becomes available.
    ldx #radio_hint
.else
    ldx #survey_hint
.endif
    jmp chart_line
.endproc

.proc blip
    .a16
    ldx #6
    stx a:BEEP
    ; Fall through to the shared command sender.
.endproc
.proc tone
    .a16
    tax
    sep #$20
    .a8
    lda a:EPOCH
    beq @done
    inc a
    bne :+
    inc a
:
    sta a:EPOCH
    txa
    sta a:$2141
    lda a:EPOCH
    sta a:$2140
@done:
    rep #$20
    .a16
    rts
.endproc

; Repaint the 22 track cells and beacon in each lane on a transition.
.proc paint
    .a16
    ldx #0
@lane:
    lda rows,x
    sta VMADD
    sep #$20
    .a8
    lda #31
    sta VMDATAL
    lda #0
    sta VMDATAL
    ldy #0
@track:
    lda rail,y
    sta VMDATAL
    iny
    cpy #22
    bne @track
    rep #$20
    .a16
    inx
    inx
    cpx #6
    bne @lane
    ldx #0
@lamps:
    txa
    clc
    adc #4*128+24
    sta VMADD
    lda masks,x
    and a:HITS
    and #255
    sep #$20
    .a8
    beq @dark
    lda #37
    bra @lamp
@dark:
    lda #36
@lamp:
    sta VMDATAL
    rep #$20
    .a16
    inx
    cpx #3
    bne @lamps
    jsr message
    lda a:PHASE
    cmp #1
    bne @done
    jsr traffic
@done:
    rts
.endproc

.proc traffic
    .a16
    ldx #0
@beacons:
    lda rows,x
    sta VMADD
    txa
    lsr
    cmp a:LANE
    sep #$20
    .a8
    beq @selected
    lda #31
    bra @write
@selected:
    lda #32
@write:
    sta VMDATAL
    rep #$20
    .a16
    inx
    inx
    cpx #6
    bne @beacons
    lda a:WAVE
    asl
    tax
    lda rows,x
    clc
    adc #2
    adc a:COLUMN
    sta VMADD
    ldx a:COLUMN
    beq @head
    dec a
    sta VMADD
    sep #$20
    .a8
    lda rail-1,x
    sta VMDATAL
    rep #$20
    .a16
@head:
    sep #$20
    .a8
    lda #33
    cpx #14
    bcc :+
    lda #34
:
    sta VMDATAL
    rep #$20
    .a16
    rts
.endproc

.proc message
    .a16
    lda #23*128+2
    sta VMADD
    lda a:STATUS
    asl
    tax
    lda messages,x
    tax
    sep #$20
    .a8
    ldy #28
@text:
    lda a:0,x
    beq @spaces
    inx
    cmp #32
    bne :+
    lda #64
:
    sec
    sbc #64
    sta VMDATAL
    dey
    bne @text
    bra @done
@spaces:
    stz VMDATAL
    dey
    bne @spaces
@done:
    rep #$20
    .a16
    rts
.endproc

.ifdef COMET_GAME
.include "signoff.inc"
.endif
.include "pad_map.inc"
.include "station_audio.inc"
rows: .word 11*128+3,15*128+3,19*128+3
masks: .byte 1,2,4,0
rail: .repeat 14,I
    .byte 28
.endrepeat
.byte 29,30,30,30,30,30,30,35
messages: .word launch,steady,early,wrong,saved,missed,zero,one,two,three
launch: .asciiz "A LAUNCH   HOLD Y TO SURVEY"
steady: .asciiz "ARM THE LIT LANE AT THE GATE"
early: .asciiz "TOO SOON   WAIT FOR AMBER"
wrong: .asciiz "WRONG LANE   FOLLOW THE TAIL"
saved: .asciiz "REDIRECTED   NEXT APPROACH"
missed: .asciiz "MISSED   WATCH THE NEXT LANE"
zero: .asciiz "NONE SAVED   A TO RETRY"
one: .asciiz "ONE SAVED   A TO RETRY"
two: .asciiz "TWO SAVED   A TO RETRY"
three: .asciiz "ALL SAFE   A TO FLY AGAIN"
controls: .asciiz "UP DOWN STEER   A REDIRECT"
.ifndef COMET_GAME
survey_hint: .asciiz "A RETRY   HOLD Y TO SURVEY"
.endif
rti_stub: rti
.byte "TOKENS4SNES-DISPATCH",0
palette: .res 32
chart: .res 896
tiles: .res 8192
.segment "HEADER"
.byte "SUPER COMET DISPATCH "
.byte $20,0,5,0,1,0,0
.word 0,0
.segment "VECTORS"
.word 0,0,rti_stub,rti_stub,rti_stub,rti_stub,0,rti_stub
.word 0,0,rti_stub,0,rti_stub,rti_stub,reset,rti_stub
