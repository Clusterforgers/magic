/**
 * The emoji one can call by name in the chat: one line each, the emoji, its names and further words that find it.
 *
 * The names are a selection of gemoji 8.1.0 (https://github.com/wooorm/gemoji), whose names come from GitHub's gemoji
 * (https://github.com/github/gemoji). Both are under the MIT licence:
 *
 * (The MIT License)
 *
 * Copyright (c) 2014 Titus Wormer <tituswormer@gmail.com>
 *
 * Permission is hereby granted, free of charge, to any person obtaining
 * a copy of this software and associated documentation files (the
 * 'Software'), to deal in the Software without restriction, including
 * without limitation the rights to use, copy, modify, merge, publish,
 * distribute, sublicense, and/or sell copies of the Software, and to
 * permit persons to whom the Software is furnished to do so, subject to
 * the following conditions:
 *
 * The above copyright notice and this permission notice shall be
 * included in all copies or substantial portions of the Software.
 *
 * THE SOFTWARE IS PROVIDED 'AS IS', WITHOUT WARRANTY OF ANY KIND,
 * EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
 * MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT.
 * IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
 * CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT,
 * TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE
 * SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
 */
export const EMOJI_GROUPS: readonly (readonly [group: string, lines: string])[] = [
  [
    'Faces',
    `😀 grinning smile,happy
😃 smiley happy,joy,haha
😄 smile happy,joy,laugh,pleased
😁 grin
😆 laughing,satisfied happy,haha
😅 sweat_smile hot
🤣 rofl lol,laughing
😂 joy tears
🙂 slightly_smiling_face
🙃 upside_down_face
🫠 melting_face sarcasm,dread
😉 wink flirt
😊 blush proud
😇 innocent angel
🥰 smiling_face_with_three_hearts love
😍 heart_eyes love,crush
🤩 star_struck eyes
😘 kissing_heart flirt
☺️ relaxed blush,pleased
🥲 smiling_face_with_tear
😋 yum tongue,lick
😛 stuck_out_tongue
😜 stuck_out_tongue_winking_eye prank,silly
🤪 zany_face goofy,wacky
😝 stuck_out_tongue_closed_eyes prank
🤑 money_mouth_face rich
🤗 hugs
🤭 hand_over_mouth quiet,whoops
🫢 face_with_open_eyes_and_hand_over_mouth gasp,shock
🫣 face_with_peeking_eye
🤫 shushing_face silence,quiet
🤔 thinking
🫡 saluting_face respect
🤐 zipper_mouth_face silence,hush
🤨 raised_eyebrow suspicious
😐 neutral_face meh
😑 expressionless
😶 no_mouth mute,silence
🫥 dotted_line_face invisible
😶‍🌫️ face_in_clouds
😏 smirk smug
😒 unamused meh
🙄 roll_eyes
😬 grimacing
😮‍💨 face_exhaling
🤥 lying_face liar
🫨 shaking_face shock
😌 relieved whew
😔 pensive
😪 sleepy tired
🤤 drooling_face
😴 sleeping zzz
😷 mask sick,ill
🤒 face_with_thermometer sick
🤕 face_with_head_bandage hurt
🤢 nauseated_face sick,barf,disgusted
🤮 vomiting_face barf,sick
🤧 sneezing_face achoo,sick
🥵 hot_face heat,sweating
🥶 cold_face freezing,ice
🥴 woozy_face groggy
😵 dizzy_face
😵‍💫 face_with_spiral_eyes
🤯 exploding_head mind,blown
🤠 cowboy_hat_face
🥳 partying_face celebration,birthday
🥸 disguised_face
😎 sunglasses cool
🤓 nerd_face geek,glasses
🧐 monocle_face
😕 confused
🫤 face_with_diagonal_mouth confused
😟 worried nervous
🙁 slightly_frowning_face
☹️ frowning_face
😮 open_mouth surprise,impressed,wow
😯 hushed silence,speechless
😲 astonished amazed,gasp
😳 flushed
🥺 pleading_face puppy,eyes
🥹 face_holding_back_tears tears,gratitude
😦 frowning
😧 anguished stunned
😨 fearful scared,shocked,oops
😰 cold_sweat nervous
😥 disappointed_relieved phew,sweat,nervous
😢 cry sad,tear
😭 sob sad,cry,bawling
😱 scream horror,shocked
😖 confounded
😣 persevere struggling
😞 disappointed sad
😓 sweat
😩 weary tired
😫 tired_face upset,whine
🥱 yawning_face
😤 triumph smug
😡 rage,pout angry
😠 angry mad,annoyed
🤬 cursing_face foul
😈 smiling_imp devil,evil,horns
👿 imp angry,devil,evil,horns
💀 skull dead,danger,poison
☠️ skull_and_crossbones danger,pirate
🤡 clown_face
👹 japanese_ogre monster
👺 japanese_goblin
👻 ghost halloween
👽 alien ufo
👾 space_invader game,retro
🤖 robot
😺 smiley_cat
😸 smile_cat
😹 joy_cat
😻 heart_eyes_cat
😽 kissing_cat
🙀 scream_cat horror
😿 crying_cat_face sad,tear
😾 pouting_cat
🙈 see_no_evil monkey,blind,ignore
🙉 hear_no_evil monkey,deaf
🙊 speak_no_evil monkey,mute,hush
💘 cupid love,heart
💝 gift_heart chocolates
💖 sparkling_heart
💗 heartpulse
💓 heartbeat
💞 revolving_hearts
💕 two_hearts
💟 heart_decoration
❣️ heavy_heart_exclamation
💔 broken_heart
❤️‍🔥 heart_on_fire
❤️‍🩹 mending_heart
❤️ heart love
🩷 pink_heart
🧡 orange_heart
💛 yellow_heart
💚 green_heart
💙 blue_heart
🩵 light_blue_heart
💜 purple_heart
🤎 brown_heart
🖤 black_heart
🩶 grey_heart
🤍 white_heart
💋 kiss lipstick
💯 100 score,perfect
💢 anger angry
💥 boom,collision explode
💫 dizzy star
💦 sweat_drops water,workout
💨 dash wind,blow,fast
💬 speech_balloon comment
👁️‍🗨️ eye_speech_bubble
🗨️ left_speech_bubble
🗯️ right_anger_bubble
💭 thought_balloon thinking
💤 zzz sleeping`,
  ],
  [
    'People',
    `👋 wave goodbye
✋ hand,raised_hand highfive,stop
🖖 vulcan_salute prosper,spock
👌 ok_hand
🤌 pinched_fingers
🤏 pinching_hand
✌️ v victory,peace
🤞 crossed_fingers luck,hopeful
🤟 love_you_gesture
🤘 metal
🤙 call_me_hand
👈 point_left
👉 point_right
👆 point_up_2
👇 point_down
☝️ point_up
👍 thumbsup,+1 approve,ok
👎 thumbsdown,-1 disapprove,bury
✊ fist_raised,fist power
👊 fist_oncoming,facepunch,punch attack
👏 clap praise,applause
🙌 raised_hands hooray
👐 open_hands
🤝 handshake deal
🙏 pray please,hope,wish
✍️ writing_hand
💪 muscle flex,bicep,strong,workout
🧠 brain
👀 eyes look,see,watch
👅 tongue taste
🤦 facepalm
🤷 shrug
🙋 raising_hand
🙇 bow respect,thanks
🕵️ detective sleuth
🥷 ninja
🧙 mage wizard
🧚 fairy
🧛 vampire
🧜 merperson
🧝 elf
🧞 genie
🧟 zombie
🧌 troll
🦸 superhero
🦹 supervillain
💃 woman_dancing,dancer dress
🏃 runner,running exercise,workout,marathon
👣 footprints feet,tracks
🎅 santa christmas
👼 angel`,
  ],
  [
    'Nature',
    `🐵 monkey_face
🐶 dog pet
🐱 cat pet
🦁 lion
🐯 tiger
🐴 horse
🦄 unicorn
🦌 deer
🐮 cow
🐷 pig
🐗 boar
🐭 mouse
🐹 hamster pet
🐰 rabbit bunny
🐻 bear
🐼 panda_face
🐨 koala
🐔 chicken
🐦 bird
🐧 penguin
🕊️ dove peace
🦅 eagle
🦆 duck
🦢 swan
🦉 owl
🐸 frog
🐊 crocodile
🐢 turtle slow
🦎 lizard
🐍 snake
🐲 dragon_face
🐉 dragon
🦕 sauropod dinosaur
🦖 t-rex dinosaur
🐳 whale sea
🐬 dolphin,flipper
🐟 fish
🦈 shark
🐙 octopus
🐌 snail slow
🦋 butterfly
🐛 bug
🐜 ant
🐝 bee,honeybee
🪲 beetle
🕷️ spider
🕸️ spider_web
🦂 scorpion
🐺 wolf
🦊 fox_face
🦝 raccoon
🦔 hedgehog
🦇 bat
🦥 sloth
💐 bouquet flowers
🌸 cherry_blossom flower,spring
🌹 rose flower
🌻 sunflower
🌷 tulip flower
🌱 seedling plant
🌲 evergreen_tree wood
🌳 deciduous_tree wood
🌴 palm_tree
🌵 cactus
🍀 four_leaf_clover luck
🍁 maple_leaf canada
🍂 fallen_leaf autumn
🍄 mushroom fungus
🐾 feet,paw_prints
🌍 earth_africa globe,world,international
🌋 volcano
⛰️ mountain
🏝️ desert_island
🏠 house
⌛ hourglass time
⏳ hourglass_flowing_sand time
⌚ watch time
⏰ alarm_clock morning
⏱️ stopwatch
🌙 crescent_moon night
🌕 full_moon
☀️ sunny weather
⭐ star
🌟 star2
🌠 stars
☁️ cloud
⛈️ cloud_with_lightning_and_rain
🌈 rainbow
☔ umbrella rain,weather
⚡ zap lightning,thunder
❄️ snowflake winter,cold,weather
⛄ snowman winter
☄️ comet
🔥 fire burn
💧 droplet water
🌊 ocean sea
🚀 rocket ship,launch
🛸 flying_saucer ufo
🚋 train
🚗 car,red_car
🛑 stop_sign
🚧 construction wip
🏰 european_castle`,
  ],
  [
    'Food',
    `🍉 watermelon
🍌 banana fruit
🍎 apple
🍑 peach
🍒 cherries fruit
🍓 strawberry fruit
🥑 avocado
🌶️ hot_pepper spicy
🌽 corn
🍞 bread toast
🧀 cheese
🍖 meat_on_bone
🍗 poultry_leg meat,chicken
🥓 bacon
🍔 hamburger burger
🍟 fries
🍕 pizza
🌭 hotdog
🥪 sandwich
🌮 taco
🌯 burrito
🥚 egg
🍿 popcorn
🍣 sushi
🍪 cookie
🎂 birthday party
🍰 cake dessert
🍫 chocolate_bar
🍬 candy sweet
☕ coffee cafe,espresso
🍵 tea green,breakfast
🍶 sake
🍾 champagne bottle,bubbly,celebration
🍷 wine_glass
🍸 cocktail drink
🍺 beer drink
🍻 beers drinks
🥃 tumbler_glass whisky
🥤 cup_with_straw
🧂 salt`,
  ],
  [
    'Play',
    `🎃 jack_o_lantern halloween
🎄 christmas_tree
🎆 fireworks festival,celebration
🎇 sparkler
🧨 firecracker
✨ sparkles shiny
🎈 balloon party,birthday
🎉 tada hooray,party
🎊 confetti_ball
🎁 gift present,birthday,christmas
🎀 ribbon
🏆 trophy award,contest,winner
🏅 medal_sports gold,winner
🥇 1st_place_medal gold
🥈 2nd_place_medal silver
🥉 3rd_place_medal bronze
⚽ soccer sports
🏀 basketball sports
🎯 dart target
🎳 bowling
🎣 fishing_pole_and_fish
🔮 crystal_ball fortune
🪄 magic_wand
🎮 video_game play,controller,console
🎲 game_die dice,gambling
🧩 jigsaw
♟️ chess_pawn
🃏 black_joker
🎴 flower_playing_cards
🎭 performing_arts theater,drama
🎨 art design,paint
♠️ spades
♥️ hearts
♦️ diamonds
♣️ clubs
🧸 teddy_bear`,
  ],
  [
    'Things',
    `👑 crown king,queen,royal
🎩 tophat hat,classy
💍 ring wedding,marriage,engaged
💎 gem diamond
🔊 loud_sound volume
🔇 mute sound,volume
🔔 bell sound,notification
🔕 no_bell volume,off
🎵 musical_note
🎸 guitar rock
🥁 drum
🎤 microphone sing
📞 telephone_receiver phone,call
🔋 battery power
💻 computer desktop,screen
🔍 mag search,zoom
🕯️ candle
💡 bulb idea,light
📖 book,open_book
📚 books library
📜 scroll document
📄 page_facing_up document
💰 moneybag dollar,cream
🪙 coin
✉️ envelope letter,email
📦 package shipping
✏️ pencil2
📝 memo,pencil document,note
📆 calendar schedule
📈 chart_with_upwards_trend graph,metrics
📌 pushpin location
📎 paperclip
✂️ scissors cut
🔒 lock security,private
🔓 unlock security
🔑 key lock,password
🔨 hammer tool
🪓 axe
⛏️ pick
⚔️ crossed_swords
🗡️ dagger
🏹 bow_and_arrow archery
🛡️ shield
🔧 wrench tool
⚙️ gear
⚖️ balance_scale
⛓️ chains
🧲 magnet
⚗️ alembic
🧪 test_tube
🔬 microscope science,laboratory,investigate
🔭 telescope
💊 pill health,medicine
🚪 door
🛏️ bed
⚰️ coffin funeral
🪦 headstone
🗿 moyai stone
💣 bomb boom
👓 eyeglasses glasses`,
  ],
  [
    'Signs',
    `⚠️ warning wip
🚫 no_entry_sign block,forbidden
☢️ radioactive
☣️ biohazard
⬆️ arrow_up
➡️ arrow_right
⬇️ arrow_down
⬅️ arrow_left
🔄 arrows_counterclockwise sync
♾️ infinity
❓ question confused
❗ exclamation,heavy_exclamation_mark bang
‼️ bangbang
⁉️ interrobang
♻️ recycle environment,green
✅ white_check_mark
❌ x
➕ heavy_plus_sign
➖ heavy_minus_sign
⭕ o
🆗 ok yes
🆘 sos help,emergency
🔴 red_circle
🟠 orange_circle
🟡 yellow_circle
🟢 green_circle
🔵 large_blue_circle
🟣 purple_circle
⚫ black_circle
⚪ white_circle`,
  ],
]
