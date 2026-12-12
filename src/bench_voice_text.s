; A small English pronunciation bench. Game input remains editable on the
; cartridge; neither the host nor the SPC700 supplies an utterance list.
.p816
.smart
.include "hw.inc"
.include "ppu_init.inc"
.segment "CODE"
PAD = $12
EPOCH = $16
CURSOR = $0300
LENGTH = $0302
COUNT = $0304
NEXT = $0306
PLAYING = $0308
UNKNOWN = $030a
DICTIONARY = $030c
SCAN = $030e
EDGE = $0310
WRITE = $0312
TICKS = $0314
OLD_CURSOR = $0316
OLD_LENGTH = $0318
OLD_PLAYING = $031a
OLD_UNKNOWN = $031c
DIRTY = $031e
WIDTH = $0360
TIMES = $0370
HUD = $0400
TEXT = $0320
QUEUE = $0340
CAP = 20
FONT = PORTRAIT_BYTES/32-27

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
    lda #0
    tcd
    phk
    plb
    ldx #190
@clear:
    stz a:HUD,x
    dex
    dex
    bpl @clear
    ; A button held through power-on is not a press until it is released.
    lda #$ffff
    sta a:PAD
    sta a:OLD_CURSOR
    stz a:DIRTY
    stz a:TICKS
    stz a:CURSOR
    stz a:PLAYING
    stz a:UNKNOWN
    stz a:COUNT
    stz a:NEXT
    stz a:DICTIONARY
    lda #4
    sta a:LENGTH
    lda #$4f53
    sta a:TEXT
    lda #$5055
    sta a:TEXT+2
    sep #$20
    .a8
    lda #$80
    sta INIDISP
    ppu_quiet
    stz NMITIMEN
    jsr portrait_init
    jsr install_station_audio
    sta a:EPOCH
    lda #1
    sta NMITIMEN
@active:
    lda a:$4212
    bmi @active
@blank:
    lda a:$4212
    bpl @blank
@busy:
    lda a:$4212
    bpl @active
    and #1
    beq @busy
@read:
    lda a:$4212
    and #1
    bne @read
    jsr upload_hud
    jsr portrait_poll
    rep #$20
    .a16
    inc a:TICKS
    lda a:PAD
    eor #$ffff
    and a:$4218
    sta a:EDGE
    lda a:$4218
    sta a:PAD
    lda a:EDGE
    bit #$8000
    beq @edit
    stz a:PLAYING
    lda #255
    jsr send
    bra @display
@edit:
    lda a:PLAYING
    bne @advance
    jsr edit
@advance:
    jsr advance
@display:
    jsr display
    sep #$20
    .a8
    bra @active
.endproc

.proc edit
    .a16
    .i16
    lda a:EDGE
    bit #$1000
    beq @erase
    stz a:LENGTH
    stz a:UNKNOWN
    rts
@erase:
    bit #$4000
    beq @add
    lda a:LENGTH
    beq @done
    dec a:LENGTH
    stz a:UNKNOWN
    rts
@add:
    bit #$0080
    beq @speak
    ldx a:LENGTH
    cpx #CAP
    bcs @done
    lda a:CURSOR
    jsr letter
    sep #$20
    .a8
    sta a:TEXT,x
    rep #$20
    .a16
    inc a:LENGTH
    stz a:UNKNOWN
    rts
@speak:
    bit #$0040
    beq @right
    jsr compile
    lda a:COUNT
    beq @done
    lda #1
    sta a:PLAYING
    rts
@right:
    ldx #1
    bit #$0100
    bne @move
    ldx #26
    bit #$0200
    bne @move
    ldx #5
    bit #$0800
    bne @move
    ldx #22
    bit #$0400
    beq @done
@move:
    txa
    clc
    adc a:CURSOR
    cmp #27
    bcc :+
    sbc #27
:
    sta a:CURSOR
@done:
    rts
.endproc

.proc letter
    .a16
    cmp #26
    beq @space
    clc
    adc #'A'
    rts
@space:
    lda #' '
    rts
.endproc

.proc send
    .a16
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

.proc advance
    .a16
    lda a:PLAYING
    beq @done
    sep #$20
    .a8
    lda a:$2140
    cmp a:EPOCH
    bne @wait
    lda a:$2142
    cmp #$ff
    bne @wait
    rep #$20
    .a16
    ldx a:NEXT
    cpx a:COUNT
    bcs @end
    txa
    asl
    tax
    lda a:TICKS
    sta a:TIMES,x
    ldx a:NEXT
    lda a:QUEUE,x
    inc a:NEXT
    jmp send
@end:
    stz a:PLAYING
@done:
    rts
@wait:
    rep #$20
    .a16
    rts
.endproc

; Every rule consumes at least as many letters as the events it emits.
; The 20-byte input and output are independently bounded by this invariant.
.proc compile
    .a16
    .i16
    stz a:SCAN
    stz a:COUNT
    stz a:NEXT
    stz a:UNKNOWN
    stz a:DICTIONARY
@loop:
    ldx a:SCAN
    cpx a:LENGTH
    bcc :+
    rts
:
    jsr exception
    bcs @loop
    ldx a:SCAN
    lda a:TEXT,x
    and #255
    inc a:SCAN
    cmp #'O'
    bne @single
    ldx a:SCAN
    cpx a:LENGTH
    bcs @unknown
    lda a:TEXT,x
    and #255
    cmp #'O'
    bne @unknown
    inc a:SCAN
    lda #2
    bra @emit
@single:
    ldx #10
@find:
    cmp singles,x
    beq @found
    dex
    dex
    bpl @find
@unknown:
    inc a:UNKNOWN
    lda #5
    bra @emit
@found:
    txa
    lsr
@emit:
    jsr emit
    bra @loop
.endproc
singles: .word 'M','A','U','P','S',' '

.proc exception
    .a16
    .i16
    ; A four-letter override may appear only as one complete word.
    cpx #0
    beq @length
    lda a:TEXT-1,x
    and #255
    cmp #' '
    bne @miss
@length:
    txa
    clc
    adc #4
    cmp a:LENGTH
    bcc @boundary
    bne @miss
    bra @word
@boundary:
    tay
    lda a:TEXT,y
    and #255
    cmp #' '
    bne @miss
@word:
    lda a:TEXT,x
    cmp #$4f53
    bne @miss
    lda a:TEXT+2,x
    cmp #$5055
    beq @soup
    cmp #$454d
    bne @miss
    lda #4
    jsr emit
    lda #1
    jsr emit
    lda #0
    bra @last
@soup:
    lda #4
    jsr emit
    lda #2
    jsr emit
    lda #3
@last:
    jsr emit
    lda a:SCAN
    clc
    adc #4
    sta a:SCAN
    inc a:DICTIONARY
    sec
    rts
@miss:
    clc
    rts
.endproc

.proc emit
    .a16
    ldx a:COUNT
    sep #$20
    .a8
    sta a:QUEUE,x
    rep #$20
    .a16
    inc a:COUNT
    rts
.endproc

.proc upload_hud
    .a8
    .i16
    lda a:DIRTY
    beq @done
    stz a:DIRTY
    ; Set the two VRAM word-address bytes for row 24 of map page $20.
    ; The HUD covers rows 24 to 26. Row 25 stays blank between its lines.
    lda #<(24*32)
    sta VMADD
    lda #$20+>(24*32)
    sta VMADD+1
    lda #1
    sta a:$4300
    lda #$18
    sta a:$4301
    ldx #HUD
    stx a:$4302
    stz a:$4304
    ldx #192
    stx a:$4305
    lda #1
    sta a:$420b
@done:
    rts
.endproc

.proc put
    .a16
    .i16
    phx
    ldx a:WRITE
    sta a:HUD,x
    inx
    inx
    stx a:WRITE
    plx
    rts
.endproc

.proc glyph
    .a16
    and #255
    cmp #' '
    beq @blank
    sec
    sbc #'A'-1
    bra @write
@blank:
    lda #0
@write:
    clc
    adc #FONT
    jsr put
    rts
.endproc

.proc line
    .a16
    .i16
    ; Fill one field of A cells, clearing any previous longer message.
    sta a:WIDTH
    ldy #0
@copy:
    lda a:0,x
    and #255
    beq @pad
    jsr glyph
    inx
    iny
    bra @copy
@pad:
    cpy a:WIDTH
    bcs @done
    lda #FONT
    jsr put
    iny
    bra @pad
@done:
    rts
.endproc

.proc display
    .a16
    .i16
    ; No HUD traffic during stable speech. A changed input, selected
    ; letter or status publishes one 192-byte transfer at the next VBlank.
    lda a:CURSOR
    cmp a:OLD_CURSOR
    bne @changed
    lda a:LENGTH
    cmp a:OLD_LENGTH
    bne @changed
    lda a:PLAYING
    cmp a:OLD_PLAYING
    bne @changed
    lda a:UNKNOWN
    cmp a:OLD_UNKNOWN
    bne @changed
    rts
@changed:
    lda a:CURSOR
    sta a:OLD_CURSOR
    lda a:LENGTH
    sta a:OLD_LENGTH
    lda a:PLAYING
    sta a:OLD_PLAYING
    lda a:UNKNOWN
    sta a:OLD_UNKNOWN
    lda #1
    sta a:DIRTY
    ; Row 24: PICK and the selected character in columns 2 to 13, then a
    ; 16-cell status from column 14. Row 26: the typed text.
    lda #4
    sta a:WRITE
    ldx #pick
    lda #12
    jsr line
    lda #14
    sta a:WRITE
    lda a:CURSOR
    cmp #26
    bne @one
    ldx #space
    ; The field has five characters for SPACE.
    ldy #5
@space:
    lda a:0,x
    jsr glyph
    inx
    dey
    bne @space
    bra @status
@one:
    jsr letter
    jsr glyph
@status:
    lda #28
    sta a:WRITE
    ldx #unknown
    lda a:UNKNOWN
    bne @finish
    ldx #speaking
    lda a:PLAYING
    bne @finish
    ldx #full
    lda a:LENGTH
    cmp #CAP
    bcs @finish
    ldx #ready
@finish:
    lda #16
    jsr line
    lda #132
    sta a:WRITE
    ldx #0
@chars:
    cpx a:LENGTH
    bcs @blank
    lda a:TEXT,x
    jsr glyph
    inx
    bra @chars
@blank:
    cpx #CAP
    bcs @done
    lda #FONT
    jsr put
    inx
    bra @blank
@done:
    rts
.endproc
pick: .asciiz "PICK"
space: .byte "SPACE"
ready: .asciiz "READY"
speaking: .asciiz "SPEAKING"
unknown: .asciiz "UNKNOWN LETTER"
full: .asciiz "TEXT FULL"
rti_stub: rti
.include "station_audio.inc"
.include "voice_portrait.inc"
.segment "HEADER"
.byte "CAPE ORION WORD LAB  "
.byte $20,0,5,0,1,0,0
.word 0,0
.segment "VECTORS"
.word 0,0,rti_stub,rti_stub,rti_stub,rti_stub,0,rti_stub
.word 0,0,rti_stub,0,rti_stub,rti_stub,reset,rti_stub
