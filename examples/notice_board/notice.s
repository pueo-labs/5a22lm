; Super Village Notice Board. Standalone consumer of the relocatable story ABI.
.p816
.smart
.include "hw.inc"
.segment "CODE"
RT_FRAGMENT_CAP = 28
.include "story_runtime.inc"
DISPLAY = $0800
TEXT = $1100
BOARD = $40
SEEN = $42
CHOICE = $44
PREVIOUS = $46
FILED = $48

; The archive backend accepts only the three ROM evidence identifiers. The
; game owns the clue bits and the return. A rejected ID cannot grant either.
.proc rt_advance
    .a16
    .i16
    ldy #0
    lda (RT_ACTIVE_ADDR),y
    and #255
    cmp #3
    bcs @unknown
    asl a
    tax
    lda responses,x
    tay
    bra @copy
@unknown:
    ldy #unknown
@copy:
    ldx #0
@letter:
    lda a:0,y
    and #255
    beq @done
    sta a:TEXT,x
    iny
    inx
    cpx #RT_FRAGMENT_CAP
    bcc @letter
@done:
    txa
    sec
    rts
responses: .word copper, lamp, owner
copper: .asciiz "MIRA LOST A COPPER KETTLE"
lamp: .asciiz "A COPPER HANDLE BY THE LAMP"
owner: .asciiz "MIRA WAITS BY THE DOOR"
unknown: .asciiz "NO SUCH POSTING"
.endproc

; DMA channel zero transfers BG1 words at VBlank, with D pointing at the
; consumer's page throughout. Use absolute registers even with D relocated.
.macro transfer source, bank, target, length
    .a8
    lda #bank
    sta a:$4304
    rep #$20
    .a16
    lda #source
    sta a:$4302
    lda #target
    sta a:$2116
    lda #length
    sta a:$4305
    sep #$20
    .a8
    lda #1
    sta a:$420b
.endmacro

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
    lda #$1200
    tcd
    lda #1
    jsr rt_init
    stz z:BOARD
    stz z:SEEN
    stz z:CHOICE
    stz z:FILED
    stz z:PREVIOUS
    sep #$20
    .a8
    lda #$8f
    sta a:$2100
    stz a:$4200
    stz a:$420c
    stz a:$2133
    stz a:$2106
    stz a:$2130
    stz a:$2131
    stz a:$212d
    lda #1
    sta a:$2105
    sta a:$210b
    sta a:$212c
    stz a:$2107
    stz a:$210d
    stz a:$210d
    lda #$ff
    sta a:$210e
    stz a:$210e
    lda #$80
    sta a:$2115
    stz a:$2121
    ldx #0
@palette:
    lda colors,x
    sta a:$2122
    inx
    cpx #32
    bne @palette
    lda #1
    sta a:$4300
    lda #$18
    sta a:$4301
    transfer tiles,0,$1000,8192
    rep #$20
    .a16
    ldx #0
@map:
    lda room_map,x
    sta a:DISPLAY,x
    inx
    inx
    cpx #1024
    bne @map
    jsr paint
    .a8
    lda #$0f
    sta a:$2100
    lda #1
    sta a:$4200
@active:
    lda a:$4212
    bmi @active
@vblank:
    lda a:$4212
    bpl @vblank
@start:
    lda a:$4212
    bpl @active
    and #1
    beq @start
@finish:
    lda a:$4212
    and #1
    bne @finish
    rep #$20
    .a16
    lda z:PREVIOUS
    eor #$ffff
    and a:$4218
    tax
    lda a:$4218
    sta z:PREVIOUS
    txa
    bit #$8000
    bne @back
    bit #$0300
    bne @select
    bit #$1080
    bne @read
    bra @idle
@back:
    jsr rt_cancel
    stz z:CHOICE
    bra @paint
@select:
    bit #$0100
    beq @left
    lda z:BOARD
    inc a
    cmp #3
    bcc @set
    lda #0
    bra @set
@left:
    lda z:BOARD
    bne :+
    lda #3
:
    dec a
@set:
    sta z:BOARD
    stz z:CHOICE
    jsr rt_cancel
    bra @paint
@read:
    lda z:BOARD
    tax
    clc
    adc #sources
    sta z:RT_PROMPT_ADDR
    stz z:RT_PROMPT_BANK
    lda #1
    sta z:RT_PROMPT_LEN
    sta z:RT_OUTPUT_LIMIT
    jsr rt_begin_job
    bcs @idle
    jsr rt_step
    lda z:RT_EPOCH
    jsr rt_get_fragment
    sta z:CHOICE
    beq @paint
    ldx z:BOARD
    lda sources,x
    and #255
    cmp #3
    bcs @paint
    cmp #2
    beq @return
    tax
    lda bits,x
    and #255
    ora z:SEEN
    sta z:SEEN
    bra @paint
@return:
    lda z:SEEN
    cmp #3
    bne @paint
    lda #1
    sta z:FILED
@paint:
    jsr paint
    jmp @active
@idle:
    sep #$20
    .a8
    jmp @active
.endproc

.proc paint
    .a16
    .i16
    ldx #1024
    lda #0
@clear:
    sta a:DISPLAY,x
    inx
    inx
    cpx #2048
    bne @clear
    ldy #title
    ldx #16*64+4
    jsr write_line
    lda z:BOARD
    asl a
    tax
    lda boards,x
    tay
    ldx #19*64+4
    jsr write_line
    lda z:CHOICE
    beq @prompt
    tax
    sep #$20
    .a8
    stz a:TEXT,x
    rep #$20
    .a16
    ldy #TEXT
    bra @detail
@prompt:
    ldy #inspect
@detail:
    ldx #21*64+4
    jsr write_line
    lda z:FILED
    beq @controls
    ldy #returned
    ldx #23*64+4
    jsr write_line
@controls:
    ldy #pad_text
    ldx #26*64+4
    jsr write_line
    sep #$20
    .a8
@out:
    lda a:$4212
    bmi @out
@in:
    lda a:$4212
    bpl @in
    transfer DISPLAY,$7e,0,2048
    rts
.endproc
.proc write_line
    .a16
@char:
    lda a:0,y
    and #255
    beq @done
    cmp #46
    bne :+
    lda #27
    bra @tile
:
    cmp #32
    bne :+
    lda #64
:
    sec
    sbc #64
@tile:
    sta a:DISPLAY,x
    inx
    inx
    iny
    bra @char
@done:
    rts
.endproc
title: .asciiz "VILLAGE NOTICE BOARD"
boards: .word missing, lantern, door
missing: .asciiz "POSTING   LOST KETTLE"
lantern: .asciiz "POSTING   EVENING LAMP"
door: .asciiz "POSTING   RETURN TO MIRA"
inspect: .asciiz "A  READ THE POSTING"
returned: .asciiz "THE KETTLE IS HOME"
pad_text: .asciiz "LEFT RIGHT  PICK   B  FOLD"
bits: .byte 1,2
sources:
.ifdef BAD_POST
.byte 0,9,2
.else
.byte 0,1,2
.endif
rti_stub: rti
.byte "TOKENS4SNES-NOTICES",0
colors: .res 32
room_map: .res 1024
tiles: .res 8192
.segment "HEADER"
.byte "VILLAGE NOTICE BOARD "
.byte $20,0,5,0,1,0,0
.word 0,0
.segment "VECTORS"
.word 0,0,rti_stub,rti_stub,rti_stub,rti_stub,0,rti_stub
.word 0,0,rti_stub,0,rti_stub,rti_stub,reset,rti_stub
