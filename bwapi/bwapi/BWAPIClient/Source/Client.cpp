#include <BWAPI/Client/Client.h>
#include <stdexcept>
#include <iostream>

#ifndef _WIN32
#include <sys/mman.h>
#include <fcntl.h>
#include <sys/socket.h>
#include <sys/un.h>
#include <unistd.h>
#include <cassert>
#include <cstring>
#include <sstream>
#include <thread>
#include <chrono>
#endif

namespace BWAPI
{
  class ClientImpl {
  };

  Client BWAPIClient;
  Client::Client()
  {}
  Client::~Client()
  {
    this->disconnect();
  }
  bool Client::isConnected() const
  {
    return this->connected;
  }
  bool Client::connect()
  {
    if (this->connected)
    {
      std::cout << "Already connected." << std::endl;
      return true;
    }
#ifndef _WIN32
    // Without O_CREAT: an empty table made here would crash whoever maps it.
    this->gameTableFileHandle = shm_open("/bwapi_shared_memory_game_list", O_RDWR, S_IRWXU);
    if (this->gameTableFileHandle < 0)
    {
      std::cerr << "Game table mapping not found." << std::endl;
      return false;
    }
    void* table = mmap(NULL, sizeof(GameTable), PROT_WRITE | PROT_READ, MAP_SHARED, gameTableFileHandle, 0);
    if (table == MAP_FAILED)
    {
      std::cerr << "Unable to map Game table." << std::endl;
      close(gameTableFileHandle);
      return false;
    }
    this->gameTable = static_cast<GameTable *>(table);

    // The longest-waiting server first, so servers are served in the order they started.
    int serverProcID = -1;
    unsigned int oldest = 0;
    for (int i = 0; i < GameTable::MAX_GAME_INSTANCES; i++)
    {
      const GameInstance& instance = gameTable->gameInstances[i];
      if (instance.serverProcessID != 0 && !instance.isConnected && (serverProcID == -1 || instance.lastKeepAliveTime < oldest))
      {
        oldest = instance.lastKeepAliveTime;
        serverProcID = instance.serverProcessID;
      }
    }
    munmap(gameTable, sizeof(GameTable));
    close(gameTableFileHandle);
    this->gameTable = nullptr;
    if (serverProcID == -1)
    {
      std::cerr << "No server proc ID" << std::endl;
      return false;
    }

    // Before connecting: the server removes this name as soon as it accepts the socket.
    std::stringstream sharedMemoryName;
    sharedMemoryName << "/bwapi_shared_memory_" << serverProcID;
    mapFileHandle = shm_open(sharedMemoryName.str().c_str(), O_RDWR, S_IRWXU);
    if (mapFileHandle < 0)
    {
      std::cerr << "Unable to open shared memory mapping: " << sharedMemoryName.str() << std::endl;
      return false;
    }
    void* mapped = mmap(NULL, sizeof(GameData), PROT_WRITE | PROT_READ, MAP_SHARED, mapFileHandle, 0);
    close(mapFileHandle);
    if (mapped == MAP_FAILED)
    {
      std::cerr << "Unable to map game data." << std::endl;
      return false;
    }

    std::stringstream communicationSocket;
    communicationSocket << "/tmp/bwapi_socket_" << serverProcID;
    struct sockaddr_un name;
    memset(&name, 0, sizeof(struct sockaddr_un));
    name.sun_family = AF_UNIX;
    strncpy(name.sun_path, communicationSocket.str().c_str(), sizeof(name.sun_path) - 1);
    syncSocket = socket(AF_UNIX, SOCK_STREAM, 0);
    if (syncSocket < 0 || ::connect(syncSocket, (const struct sockaddr *)&name, sizeof(struct sockaddr_un)) != 0)
    {
      std::cerr << "Unable to open communications socket: " << communicationSocket.str() << std::endl;
      if (syncSocket >= 0) close(syncSocket);
      syncSocket = -1;
      munmap(mapped, sizeof(GameData));
      return false;
    }
    data = static_cast<GameData *>(mapped);

    if (BWAPI::BroodwarPtr)
      delete static_cast<GameImpl *>(BWAPI::BroodwarPtr);
    BWAPI::BroodwarPtr = new GameImpl(data);

    this->connected = true;
    if (BWAPI::CLIENT_VERSION != BWAPI::Broodwar->getClientVersion())
    {
      std::cerr << "Error: Client and Server are not compatible!" << std::endl;
      std::cerr << "Client version: " << BWAPI::CLIENT_VERSION << std::endl;
      std::cerr << "Server version: " << BWAPI::Broodwar->getClientVersion() << std::endl;
      disconnect();
      std::this_thread::sleep_for(std::chrono::milliseconds{2000});
      return false;
    }

    // Wait for permission from the server before resuming.
    char code = 1;
    while (code != 2)
    {
      if (read(syncSocket, &code, 1) != 1)
      {
        std::cerr << "Unable to read from the server." << std::endl;
        disconnect();
        return false;
      }
    }
    std::cout << "Connection successful" << std::endl;
    return true;
#else
    return false;
#endif
  }
  void Client::disconnect()
  {
#ifndef _WIN32
    if (!this->connected)
      return;
    close(syncSocket);
    syncSocket = -1;
    munmap(data, sizeof(GameData));
    data = nullptr;
    this->connected = false;
    std::cout << "Disconnected" << std::endl;
    if (BWAPI::BroodwarPtr)
      delete static_cast<GameImpl *>(BWAPI::BroodwarPtr);
    BWAPI::BroodwarPtr = nullptr;
#endif
  }
  void Client::update()
  {
#ifndef _WIN32
    char code = 1;
    if (write(syncSocket, &code, 1) != 1)
    {
      std::cout << "failed, disconnecting" << std::endl;
      disconnect();
      return;
    }
    while (code != 2)
    {
      if (read(syncSocket, &code, 1) != 1)
      {
        std::cout << "failed, disconnecting" << std::endl;
        disconnect();
        return;
      }
    }

    for (int i = 0; i < data->eventCount; ++i)
    {
      EventType::Enum type(data->events[i].type);
      if (type == EventType::MatchStart)
        static_cast<GameImpl*>(BWAPI::BroodwarPtr)->onMatchStart();
      if (type == EventType::MatchFrame || type == EventType::MenuFrame)
        static_cast<GameImpl*>(BWAPI::BroodwarPtr)->onMatchFrame();
    }
    if (BWAPI::BroodwarPtr != nullptr && static_cast<GameImpl*>(BWAPI::BroodwarPtr)->inGame && !BWAPI::Broodwar->isInGame())
      static_cast<GameImpl*>(BWAPI::BroodwarPtr)->onMatchEnd();
#endif
  }
}
