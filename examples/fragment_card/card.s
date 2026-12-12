; Two scenes, one consumer-owned deferred VRAM transfer. A queues the
; current card, B advances from the first scene and invalidates its work.
.p816
.smart
.include "hw.inc"
.include "ppu_init.inc"
RT_FRAGMENT_CAP = 2
RT_LONG_CALLS = 1
SCENE = $1240
PENDING_SCENE = $1242
PENDING_EPOCH = $1244
COUNTDOWN = $1246
POSTED = $1248
REJECTED = $124a
PAD_LAST = $124c
SOURCE = $1100
STAGING = $1102
.macro call_kit entry
.ifdef FASTPATH
    jsl f:entry+$800000
.else
    jsl entry
.endif
.endmacro
.segment "KIT"
.include "story_runtime.inc"
.proc rt_advance
    .a16
.ifdef FASTPATH
    sep #$20
    .a8
    phk
    pla
    sta a:$1251
    rep #$20
    .a16
.endif
    ldy #0
    lda [RT_ACTIVE_ADDR],y
    sta a:SOURCE
    lda #2
    sec
    rts
.endproc
.segment "CODE"
.proc reset
    sei
    clc
    xce
    cld
    rep #$30
    .a16
    .i16
    ldx #$1ff
    txs
    phk
    plb
    lda #$1200
    tcd
    sep #$20
    .a8
.ifdef FASTPATH
    lda #1
    sta MEMSEL
    jml f:@fast+$800000
@fast:
    phk
    pla
    sta a:$1250
.endif
    lda #$80
    sta INIDISP
    ppu_quiet
    stz HDMAEN
    stz NMITIMEN
    stz BGMODE
    stz BG12NBA
    lda #$10
    sta BG1SC
    stz BG1HOFS
    stz BG1HOFS
    stz BG1VOFS
    stz BG1VOFS
    lda #1
    sta TM
    stz TS
    stz TMW
    stz TSW
    stz CGWSEL
    stz CGADSUB
    stz CGADD
    ldx #0
@colors:
    lda a:colors,x
    sta CGDATA
    inx
    cpx #6
    bne @colors
    lda #$80
    sta VMAIN
    rep #$20
    .a16
    stz VMADD
    ldx #8
@transparent:
    stz VMDATAL
    dex
    bne @transparent
    ldx #8
    lda #$00ff
@red:
    sta VMDATAL
    dex
    bne @red
    ldx #8
    lda #$ff00
@gold:
    sta VMDATAL
    dex
    bne @gold
    lda #$1000
    sta VMADD
    ldx #1024
@map:
    stz VMDATAL
    dex
    bne @map
    stz a:PAD_LAST
    stz a:COUNTDOWN
    stz a:POSTED
    stz a:REJECTED
    stz a:PENDING_EPOCH
    stz a:PENDING_SCENE
    lda #1
    sta a:SCENE
    call_kit rt_init_long
    lda #1
    sta z:RT_PROMPT_LEN
    sta z:RT_OUTPUT_LIMIT
    lda #SCENE
    sta z:RT_PROMPT_ADDR
    stz z:RT_PROMPT_BANK
    call_kit rt_begin_job_long
    sep #$20
    .a8
    lda #15
    sta INIDISP
    lda #1
    sta NMITIMEN
@active:
    sep #$20
    .a8
    lda a:$4212
    bmi @active
@vblank:
    lda a:$4212
    bpl @vblank
@joy_start:
    lda a:$4212
    bpl @active
    and #1
    beq @joy_start
@joy_end:
    lda a:$4212
    and #1
    bne @joy_end
    rep #$20
    .a16
    lda a:PAD_LAST
    eor #$ffff
    and a:$4218
    tax
    lda a:$4218
    sta a:PAD_LAST
    txa
    bit #$8000
    beq @queue
    lda a:SCENE
    cmp #1
    bne @service
    call_kit rt_cancel_long
    inc a:SCENE
    ; Force a genuine collision between the old DMA ticket and the new
    ; active job. The last of 255 admissions takes epoch 1 again.
    ldy #255
@reuse:
    call_kit rt_begin_job_long
    bcc :+
    jmp @fault
:
    dey
    beq @active
    call_kit rt_cancel_long
    bra @reuse
@queue:
    bit #$0080
    beq @service
    lda a:COUNTDOWN
    bne @service
    call_kit rt_step_long
    cmp #RT_DONE
    bne @service
    lda z:RT_EPOCH
    call_kit rt_get_fragment_long
    cmp #2
    bne @service
    lda a:SOURCE
    sta a:STAGING
    lda a:SCENE
    sta a:PENDING_SCENE
    lda z:RT_EPOCH
    sta a:PENDING_EPOCH
    lda #12
    sta a:COUNTDOWN
@service:
    lda a:COUNTDOWN
    beq @next
    dec a:COUNTDOWN
    bne @next
    lda a:PENDING_EPOCH
    cmp z:RT_EPOCH
    bne @discard
.ifndef OMIT_SCENE_CHECK
    lda a:PENDING_SCENE
    cmp a:SCENE
    bne @discard
.endif
    lda #($1000+14*32+16)
    sta VMADD
    lda #$1801
    sta a:$4310
    lda #STAGING
    sta a:$4312
    lda #2
    sta a:$4315
    sep #$20
    .a8
    stz a:$4314
    lda #2
    sta a:$420b
    rep #$20
    .a16
    inc a:POSTED
@next:
    jmp @active
@discard:
    inc a:REJECTED
    bra @next
@fault:
    lda #$ffff
    sta a:REJECTED
    bra @fault
.endproc
colors: .word $38c2,$109a,$1f5c
rti_stub: rti
.byte "TOKENS4SNES-FRAGMENT-CARD",0
.segment "HEADER"
.byte "FRAGMENT SCENE CARD  "
.ifdef FASTPATH
.byte $30,0,6,0,1,0,0
.else
.byte $20,0,6,0,1,0,0
.endif
.word 0,0
.segment "VECTORS"
.word 0,0,rti_stub,rti_stub,rti_stub,rti_stub,0,rti_stub
.word 0,0,rti_stub,0,rti_stub,rti_stub,reset,rti_stub
